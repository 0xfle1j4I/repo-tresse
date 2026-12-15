//! yt-dlp de bout en bout (T5.5, T5.6) : analyse d'une page, téléchargement avec progression, fin
//! du téléchargement et erreurs expliquées.
//!
//! Fin d'un téléchargement : le chemin annoncé par yt-dlp n'est jamais pris tel quel. Seul son nom
//! compte, et il doit porter le nom technique du téléchargement ; le fichier est cherché dans le
//! dossier de destination, puis renommé avec le titre (nom réservé par création exclusive, jamais
//! d'écrasement), marqué comme venu d'Internet (Windows), et les restes de yt-dlp sont retirés.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tresse_core::{ByteCount, CookieBrowser, ErrorKind, HttpUrl};
use tresse_engine::{Finished, OriginNote, Placed, finalize, mark_of_the_web, reserve_name};

use crate::arguments::{self, DownloadSpec, PageHeaders, Scope, ToolPaths, final_name, work_stem};
use crate::errors::{Explanation, classify, translate};
use crate::info::{Analysis, MAX_JSON_BYTES};
use crate::leftovers::{remove_work_files, work_files};
use crate::process::{Launch, RunError, Stdout, run};
use crate::progress::MediaProgress;
use crate::{MediaError, messages};

/// Délai d'analyse d'une vidéo.
pub const SINGLE_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(120);
/// Délai d'analyse d'une playlist (une page de 100 vidéos par requête).
pub const PLAYLIST_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(300);
/// Délai de la première analyse d'une session : le premier lancement de yt-dlp et de Deno peut
/// être très lent (antivirus qui examine des programmes neufs : plus de 2 min constatées sous
/// Windows 11, juste après leur installation, 2026-12-15).
pub const FIRST_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(300);

/// Délai d'analyse habituel d'une portée.
#[must_use]
pub const fn analysis_timeout(scope: Scope) -> Duration {
    match scope {
        Scope::Single => SINGLE_ANALYSIS_TIMEOUT,
        Scope::Playlist => PLAYLIST_ANALYSIS_TIMEOUT,
    }
}
/// Titre donné à un fichier quand ni l'utilisateur ni yt-dlp n'en donnent.
const DEFAULT_TITLE: &str = "video";

/// Échec d'une analyse ou d'un téléchargement, prêt à afficher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFailure {
    /// Nature (décide d'une nouvelle tentative).
    pub kind: ErrorKind,
    /// Message en français.
    pub message: String,
    /// Message de yt-dlp, nettoyé (texte extérieur, à afficher en texte brut).
    pub detail: Option<String>,
}

impl MediaFailure {
    /// Échec expliqué par la dernière ligne `ERROR:` de yt-dlp.
    pub fn from_tool(error_line: Option<&str>) -> Self {
        let kind = classify(error_line);
        match translate(error_line) {
            Explanation::Known(text) => Self {
                kind,
                message: text.to_owned(),
                detail: None,
            },
            Explanation::Unknown(text) => Self {
                kind,
                message: messages::UNKNOWN.to_owned(),
                detail: Some(text),
            },
        }
    }

    fn local(kind: ErrorKind, message: &str) -> Self {
        Self {
            kind,
            message: message.to_owned(),
            detail: None,
        }
    }

    /// Arrêt demandé (pause, retrait, fermeture).
    pub fn cancelled() -> Self {
        Self::local(ErrorKind::Cancelled, messages::CANCELLED)
    }

    fn from_run(error: &RunError) -> Self {
        match error {
            RunError::Cancelled => Self::cancelled(),
            RunError::Spawn(_) => Self::local(ErrorKind::Media, messages::SPAWN),
            RunError::TimedOut => Self::local(ErrorKind::Timeout, messages::TIMED_OUT),
            RunError::OutputTooLarge => Self::local(ErrorKind::Media, messages::TOO_LARGE),
            RunError::Io(_) => Self::local(ErrorKind::Media, messages::UNKNOWN),
        }
    }

    fn disk() -> Self {
        Self::local(ErrorKind::Disk, messages::DISK)
    }
}

/// Une analyse demandée.
#[derive(Debug, Clone)]
pub struct AnalysisRequest<'a> {
    /// Page.
    pub url: &'a HttpUrl,
    /// Vidéo seule ou playlist.
    pub scope: Scope,
    /// En-têtes de la page.
    pub headers: &'a PageHeaders,
    /// Navigateur dont lire les cookies (choix explicite de l'utilisateur).
    pub cookies: Option<CookieBrowser>,
    /// Délai maximal.
    pub timeout: Duration,
}

impl<'a> AnalysisRequest<'a> {
    /// Analyse avec le délai de sa portée.
    pub const fn new(
        url: &'a HttpUrl,
        scope: Scope,
        headers: &'a PageHeaders,
        cookies: Option<CookieBrowser>,
    ) -> Self {
        Self {
            url,
            scope,
            headers,
            cookies,
            timeout: analysis_timeout(scope),
        }
    }
}

/// Analyse une page : vidéo seule ou playlist (`-J --flat-playlist`), avec un délai.
pub async fn analyze(
    tools: &ToolPaths,
    work_dir: &Path,
    request: &AnalysisRequest<'_>,
    cancel: &CancellationToken,
) -> Result<Analysis, MediaFailure> {
    prepare_dir(work_dir).await?;
    let url = request.url;
    let arguments = arguments::analyze(tools, url, request.scope, request.headers, request.cookies);
    let launch = Launch {
        program: &tools.yt_dlp,
        arguments: &arguments,
        work_dir,
        stdout: Stdout::Collect {
            max_bytes: MAX_JSON_BYTES,
        },
        timeout: Some(request.timeout),
    };
    let outcome = run(&launch, |_, _| {}, cancel)
        .await
        .map_err(|error| MediaFailure::from_run(&error))?;
    // Une playlist dont certaines vidéos sont indisponibles peut finir en erreur ET donner un
    // résultat exploitable.
    let json = String::from_utf8_lossy(&outcome.stdout);
    let json = json.trim();
    if !json.starts_with('{') {
        return Err(MediaFailure::from_tool(outcome.last_error.as_deref()));
    }
    Analysis::parse(json, url).map_err(|error| match error {
        MediaError::OutputTooLarge => MediaFailure::local(ErrorKind::Media, messages::TOO_LARGE),
        _ => MediaFailure::local(ErrorKind::Media, messages::UNREADABLE),
    })
}

/// Télécharge une vidéo ; `on_progress` reçoit l'état après chaque ligne qui le change.
pub async fn download(
    tools: &ToolPaths,
    work_dir: &Path,
    spec: &DownloadSpec<'_>,
    referer: Option<&HttpUrl>,
    mut on_progress: impl FnMut(&MediaProgress) + Send,
    cancel: &CancellationToken,
) -> Result<Finished, MediaFailure> {
    let arguments: Vec<OsString> =
        arguments::download(tools, spec).map_err(|error| match error {
            MediaError::UnsupportedDirectory => {
                MediaFailure::local(ErrorKind::Disk, messages::UNSUPPORTED_DIRECTORY)
            }
            _ => MediaFailure::disk(),
        })?;
    prepare_dir(work_dir).await?;
    prepare_dir(spec.save_dir).await?;
    let files_dir = spec.temp_dir.unwrap_or(spec.save_dir);
    prepare_dir(files_dir).await?;
    let launch = Launch {
        program: &tools.yt_dlp,
        arguments: &arguments,
        work_dir,
        stdout: Stdout::Lines,
        timeout: None,
    };
    let mut progress = MediaProgress::new();
    let outcome = run(
        &launch,
        |_, line| {
            if progress.apply(line) {
                on_progress(&progress);
            }
        },
        cancel,
    )
    .await
    .map_err(|error| MediaFailure::from_run(&error))?;
    if !outcome.success {
        return Err(MediaFailure::from_tool(outcome.last_error.as_deref()));
    }

    let title = spec
        .options
        .title
        .as_ref()
        .map(|title| title.as_str().to_owned())
        .or_else(|| progress.title().map(str::to_owned))
        .unwrap_or_else(|| DEFAULT_TITLE.to_owned());
    let ending = Ending {
        save_dir: spec.save_dir.to_path_buf(),
        files_dir: files_dir.to_path_buf(),
        stem: work_stem(spec.id),
        reported: progress
            .final_path()
            .or_else(|| progress.planned_path())
            .map(str::to_owned),
        title,
        url: spec.url.clone(),
        referer: referer.cloned(),
        origin: spec.origin,
    };
    tokio::task::spawn_blocking(move || ending.finish())
        .await
        .map_err(|_| MediaFailure::disk())?
}

/// Ce qu'il faut pour terminer un téléchargement.
struct Ending {
    /// Destination du fichier fini.
    save_dir: PathBuf,
    /// Dossier où yt-dlp écrit (dossier de travail, sinon la destination).
    files_dir: PathBuf,
    stem: String,
    reported: Option<String>,
    title: String,
    url: HttpUrl,
    referer: Option<HttpUrl>,
    origin: OriginNote,
}

impl Ending {
    fn finish(self) -> Result<Finished, MediaFailure> {
        let produced = self
            .produced()
            .ok_or_else(|| MediaFailure::local(ErrorKind::Media, messages::NO_FILE))?;
        let extension = produced
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(&format!("{}.", self.stem)))
            .unwrap_or_default()
            .to_owned();
        let wanted = final_name(&self.title, &extension);
        // Marqué avant de porter son nom final : la marque suit le renommage (ADR-0015).
        mark_of_the_web(&produced, &self.url, self.referer.as_ref(), self.origin);
        let (path, file_name) =
            reserve_name(&self.save_dir, &wanted).map_err(|_| MediaFailure::disk())?;
        // Renommage, ou copie depuis le dossier de travail sur un autre disque (ADR-0017) : la
        // marque Web est alors reposée sur la copie.
        match finalize(&produced, &path) {
            Ok(Placed::Renamed) => {}
            Ok(Placed::Copied) => {
                mark_of_the_web(&path, &self.url, self.referer.as_ref(), self.origin);
            }
            Err(_) => {
                let _ = fs::remove_file(&path);
                return Err(MediaFailure::disk());
            }
        }
        remove_work_files(&self.files_dir, &self.stem);
        let size = fs::metadata(&path).map_err(|_| MediaFailure::disk())?.len();
        Ok(Finished {
            path,
            file_name,
            size: ByteCount::new(size),
        })
    }

    /// Fichier produit : le nom annoncé par yt-dlp s'il porte le nom technique, sinon le seul
    /// fichier de travail qui ressemble à un fichier fini (`<stem>.<ext>`). Toujours un fichier
    /// ordinaire du dossier de destination.
    fn produced(&self) -> Option<PathBuf> {
        let prefix = format!("{}.", self.stem);
        let finished = |name: &str| {
            name.strip_prefix(&prefix).is_some_and(|extension| {
                (1..=10).contains(&extension.len())
                    && extension.bytes().all(|b| b.is_ascii_alphanumeric())
                    && !matches!(extension, "part" | "ytdl" | "temp")
            })
        };
        let reported = self
            .reported
            .as_deref()
            .and_then(|path| Path::new(path).file_name())
            .and_then(|name| name.to_str())
            .filter(|name| finished(name))
            .map(|name| self.files_dir.join(name));
        let candidate = reported.or_else(|| {
            let found: Vec<PathBuf> = work_files(&self.files_dir, &self.stem)
                .ok()?
                .into_iter()
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(finished)
                })
                .collect();
            match found.as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            }
        })?;
        fs::symlink_metadata(&candidate)
            .is_ok_and(|meta| meta.is_file())
            .then_some(candidate)
    }
}

async fn prepare_dir(dir: &Path) -> Result<(), MediaFailure> {
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || fs::create_dir_all(dir))
        .await
        .map_err(|_| MediaFailure::disk())?
        .map_err(|_| MediaFailure::disk())
}
