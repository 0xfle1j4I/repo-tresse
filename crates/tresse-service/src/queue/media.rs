//! Vidéos dans la file (phase 5) : ajout, analyse, outils (état, installation unique partagée par
//! tous ceux qui l'attendent), transfert par yt-dlp, fin, restes (ADR-0007).
//!
//! Invariants :
//! - une seule installation des outils à la fois ; analyses et téléchargements qui en ont besoin
//!   l'attendent, puis repartent seuls ;
//! - deux analyses tournent au plus, huit attendent au plus ; une analyse récente est resservie
//!   depuis le cache (32 pages, 10 minutes), et une demande pour une analyse déjà en cours s'y
//!   rattache au lieu d'en lancer une seconde ;
//! - analyse anticipée (le navigateur montre une page vidéo, NEW-09) : sans cookies, jamais vers
//!   le réseau local, seulement si les outils sont là et qu'une place d'analyse est libre ; elle ne
//!   fait que remplir le cache ;
//! - les fichiers de travail de yt-dlp portent le nom technique du téléchargement : les retirer ne
//!   touche jamais un fichier de l'utilisateur (MED-20).

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Semaphore, mpsc};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tresse_api::{
    self as api, AddMediaRequest, AnalyzeRequest, ApiError, BackendEvent, ErrorCode, StartMode,
};
use tresse_core::{
    ByteCount, Category, ConnectionCount, CookieBrowser, DownloadEvent, DownloadId, DownloadKind,
    DownloadState, ErrorKind, Failure, HttpUrl, MediaOptions, RangeSupport, SaveDir, SpeedLimit,
    save_dir_for,
};
use tresse_engine::{Finished, OriginNote};
use tresse_media::arguments::{Scope, ToolPaths, work_stem};
use tresse_media::info::Analysis;
use tresse_media::install::InstallProgress;
use tresse_media::progress::{MediaProgress, Phase};
use tresse_media::tools::{Source, Tool, ToolState, tool_paths};
use tresse_media::ytdlp::{FIRST_ANALYSIS_TIMEOUT, MediaFailure, analysis_timeout};
use tresse_store::{Progress, StoredDownload, Validators};

use super::commands::{chosen_dir, new_id, parse_url};
use super::convert::{media_info_to_api, media_options_from_api};
use super::entry::{Entry, Running};
use super::runner::Runner;
use super::{Internal, Queue, answer, now_millis, unavailable};
use crate::handle::Reply;

/// Analyses qui tournent en même temps au plus.
const MAX_RUNNING_ANALYSES: usize = 2;
/// Analyses en cours ou en attente au plus ; au-delà, l'interface doit réessayer.
const MAX_PENDING_ANALYSES: usize = 8;
/// Analyses gardées en cache.
const CACHE_SIZE: usize = 32;
/// Durée de vie d'une analyse en cache.
const CACHE_TTL: Duration = Duration::from_secs(600);
/// Progression d'une vidéo enregistrée au plus une fois par seconde.
const SAVE_EVERY: Duration = Duration::from_secs(1);
/// Titre de vidéo gardé au plus (texte de yt-dlp, affiché en texte brut).
const MAX_TITLE_CHARS: usize = 300;

/// Vidéos impossibles ici (ligne de commande, système sans outils épinglés).
const UNSUPPORTED: &str = "Les vidéos ne sont pas prises en charge ici.";
/// Outils absents au moment de lancer yt-dlp.
const TOOLS_MISSING: &str =
    "Les composants vidéo ne sont pas installés : Réglages > Vidéos > Installer les composants.";
/// ffmpeg manque sous Linux : il vient de la distribution.
const SYSTEM_FFMPEG: &str = "yt-dlp et Deno sont installés ; ffmpeg s'installe avec le \
                             gestionnaire de paquets de votre distribution (paquet ffmpeg).";
/// Trop d'analyses demandées.
const TOO_MANY_ANALYSES: &str = "Trop d'analyses en cours : réessayez dans un instant.";
/// Étape affichée pendant l'installation des outils.
pub(super) const INSTALLING: &str = "Installation des composants vidéo...";

/// État des outils vidéo vu par la file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolsReport {
    /// État de chaque outil, dans l'ordre d'installation.
    pub states: [(Tool, ToolState); 3],
    /// Outils que Tresse sait installer et qui manquent.
    pub installable: Vec<Tool>,
}

impl ToolsReport {
    /// Outils à donner à yt-dlp ; aucun tant que yt-dlp manque.
    pub(crate) fn paths(&self) -> Option<ToolPaths> {
        tool_paths(&self.states)
    }

    /// Un outil manque que Tresse ne sait pas installer (ffmpeg du système sous Linux).
    fn system_missing(&self) -> bool {
        self.states
            .iter()
            .any(|(tool, state)| *state == ToolState::Missing && !self.installable.contains(tool))
    }
}

/// Échec de l'installation des outils.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstallFailure {
    /// Nature (une coupure réseau se retentera).
    pub kind: ErrorKind,
    /// Message en français.
    pub message: String,
}

impl InstallFailure {
    pub(crate) fn unsupported() -> Self {
        Self {
            kind: ErrorKind::Media,
            message: UNSUPPORTED.to_owned(),
        }
    }

    pub(crate) fn from_install(error: &tresse_media::install::InstallError) -> Self {
        use tresse_media::install::InstallError;
        let kind = match error {
            InstallError::Download { .. } => ErrorKind::Connection,
            InstallError::Cancelled => ErrorKind::Cancelled,
            InstallError::Io(_) => ErrorKind::Disk,
            _ => ErrorKind::Media,
        };
        Self {
            kind,
            message: error.user_message(),
        }
    }
}

/// yt-dlp absent au moment de l'appeler.
pub(crate) fn tools_missing() -> MediaFailure {
    MediaFailure {
        kind: ErrorKind::Media,
        message: TOOLS_MISSING.to_owned(),
        detail: None,
    }
}

/// Analyse confiée à l'exécuteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnalyzeJob {
    /// Page.
    pub url: HttpUrl,
    /// Vidéo seule ou playlist.
    pub scope: Scope,
    /// Navigateur dont lire les cookies (réglage).
    pub cookies: Option<CookieBrowser>,
    /// Délai maximal (`MediaState::timeout`).
    pub timeout: Duration,
}

/// Note d'origine demandée par les réglages (NEW-07).
pub(super) fn origin_note(settings: &tresse_core::Settings) -> OriginNote {
    if settings.record_origin_url {
        OriginNote::WithAttributes
    } else {
        OriginNote::MarkOnly
    }
}

/// Téléchargement vidéo confié à l'exécuteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MediaJob {
    /// Identifiant (nomme les fichiers de travail).
    pub id: DownloadId,
    /// Page de la vidéo.
    pub url: HttpUrl,
    /// Page d'origine (`Referer`).
    pub referer: Option<HttpUrl>,
    /// Agent du navigateur qui a confié la vidéo.
    pub user_agent: Option<String>,
    /// Dossier de destination.
    pub save_dir: SaveDir,
    /// Dossier des fichiers de travail (ADR-0017) ; aucun : la destination.
    pub temp_dir: Option<SaveDir>,
    /// Qualité, format, sous-titres, titre.
    pub options: MediaOptions,
    /// Connexions (fragments parallèles).
    pub connections: ConnectionCount,
    /// Limite de vitesse.
    pub speed_limit: SpeedLimit,
    /// Navigateur dont lire les cookies (réglage).
    pub cookies: Option<CookieBrowser>,
    /// Adresse d'origine notée sur le fichier terminé (réglage).
    pub origin: OriginNote,
}

/// Nouvelles d'une vidéo en cours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MediaUpdate {
    /// Octets reçus, tous flux confondus.
    pub downloaded: u64,
    /// Taille totale annoncée.
    pub total: Option<u64>,
    /// Étape en clair.
    pub phase: Option<String>,
    /// Le premier compteur d'octets est arrivé.
    pub started: bool,
    /// Titre donné par yt-dlp (texte extérieur, nettoyé).
    pub title: Option<String>,
}

impl MediaUpdate {
    pub(crate) fn from_progress(progress: &MediaProgress) -> Self {
        Self {
            downloaded: progress.downloaded(),
            total: progress.total(),
            phase: progress.phase().map(Phase::label),
            started: progress.started(),
            title: progress
                .title()
                .map(clean_title)
                .filter(|title| !title.is_empty()),
        }
    }
}

/// Titre affiché : sans caractère de contrôle ni de direction, borné.
fn clean_title(text: &str) -> String {
    use tresse_core::text::{is_bidi_control, is_control};
    let cleaned: String = text
        .chars()
        .filter(|&c| !is_control(c) && !is_bidi_control(c))
        .take(MAX_TITLE_CHARS)
        .collect();
    cleaned.trim().to_owned()
}

/// Analyse en cache : adresse normalisée, portée, cookies du navigateur lus ou non (une analyse
/// anticipée, sans cookies, ne sert pas une demande qui en veut).
pub(super) type CacheKey = (String, Scope, bool);

/// Ce qui attend l'installation des outils.
#[derive(Debug)]
pub(super) enum ToolsWaiter {
    /// `installTools`.
    Install(Reply<()>),
    /// Analyse demandée.
    Analyze(AnalyzeJob, CacheKey, Reply<api::MediaInfo>),
    /// Téléchargement vidéo prêt à partir.
    Download(DownloadId),
}

/// État des vidéos dans l'acteur.
#[derive(Debug)]
pub(super) struct MediaState {
    /// Installation en cours (pour l'arrêter à la fermeture).
    installing: Option<CancellationToken>,
    /// Demandeurs en attente des outils.
    waiters: Vec<ToolsWaiter>,
    /// Analyses en cours ou en attente.
    analyses: usize,
    /// Places d'analyse.
    permits: Arc<Semaphore>,
    /// Arrête les analyses à la fermeture.
    stop: CancellationToken,
    /// Analyses récentes, de la plus ancienne à la plus récente.
    cache: VecDeque<(CacheKey, Instant, Analysis)>,
    /// Analyses en cours (ou qui attendent les outils) et les demandes qui s'y sont rattachées.
    running: Vec<(CacheKey, Vec<Reply<api::MediaInfo>>)>,
    /// Une analyse a abouti depuis le lancement : les outils démarrent vite.
    proven: bool,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            installing: None,
            waiters: Vec::new(),
            analyses: 0,
            permits: Arc::new(Semaphore::new(MAX_RUNNING_ANALYSES)),
            stop: CancellationToken::new(),
            cache: VecDeque::new(),
            running: Vec::new(),
            proven: false,
        }
    }
}

impl MediaState {
    /// Délai d'une analyse : long tant qu'aucune n'a abouti depuis le lancement (premier
    /// démarrage des outils, parfois très lent), habituel ensuite.
    fn timeout(&self, scope: Scope) -> Duration {
        if self.proven {
            analysis_timeout(scope)
        } else {
            FIRST_ANALYSIS_TIMEOUT.max(analysis_timeout(scope))
        }
    }

    fn cached(&mut self, key: &CacheKey) -> Option<Analysis> {
        let now = Instant::now();
        self.cache
            .retain(|(_, at, _)| now.duration_since(*at) < CACHE_TTL);
        self.cache
            .iter()
            .find(|(cached, _, _)| cached == key)
            .map(|(_, _, analysis)| analysis.clone())
    }

    /// Rattache la demande à une analyse en cours de la même page ; la rend sinon.
    fn join(
        &mut self,
        key: &CacheKey,
        reply: Reply<api::MediaInfo>,
    ) -> Option<Reply<api::MediaInfo>> {
        match self.running.iter_mut().find(|(running, _)| running == key) {
            Some((_, joined)) => {
                joined.push(reply);
                None
            }
            None => Some(reply),
        }
    }

    /// Fin d'une analyse : les demandes rattachées.
    fn finished(&mut self, key: &CacheKey) -> Vec<Reply<api::MediaInfo>> {
        match self.running.iter().position(|(running, _)| running == key) {
            Some(index) => self.running.swap_remove(index).1,
            None => Vec::new(),
        }
    }

    fn remember(&mut self, key: CacheKey, analysis: Analysis) {
        self.cache.retain(|(cached, _, _)| *cached != key);
        while self.cache.len() >= CACHE_SIZE {
            self.cache.pop_front();
        }
        self.cache.push_back((key, Instant::now(), analysis));
    }

    /// Fermeture : installation et analyses arrêtées.
    pub(super) fn stop(&mut self) {
        self.stop.cancel();
        if let Some(installing) = self.installing.take() {
            installing.cancel();
        }
    }
}

/// Erreur d'analyse pour l'interface : le message en français, ou celui de yt-dlp s'il n'a pas de
/// traduction.
fn api_error_of(failure: &MediaFailure) -> ApiError {
    let message = match &failure.detail {
        Some(detail) => format!("yt-dlp : {detail}"),
        None => failure.message.clone(),
    };
    match failure.kind {
        ErrorKind::Disk => ApiError::new(ErrorCode::DiskFull, &message),
        ErrorKind::Connection | ErrorKind::Timeout | ErrorKind::Server | ErrorKind::Busy => {
            ApiError::new(ErrorCode::Busy, &message)
        }
        ErrorKind::Cancelled => ApiError::new(ErrorCode::Unavailable, &message),
        _ => ApiError::invalid("url", message),
    }
}

/// Échec d'une vidéo, tel qu'il est gardé.
fn failure_record(failure: &MediaFailure) -> Failure {
    let kept = Failure::new(failure.kind, &failure.message)
        .unwrap_or_else(|_| Failure::generic(failure.kind));
    match &failure.detail {
        Some(detail) => kept.with_server_detail(detail),
        None => kept,
    }
}

impl<R: Runner> Queue<R> {
    /// `addMediaDownload` : une vidéo rangée dans Vidéos ou Musique (ou le dossier choisi).
    pub(super) async fn add_media(
        &mut self,
        request: AddMediaRequest,
    ) -> Result<api::DownloadSnapshot, ApiError> {
        if self.runner.tools().is_none() {
            return Err(unavailable(UNSUPPORTED));
        }
        let (url, _) = parse_url(&request.url)?;
        let options = media_options_from_api(&request.options);
        let chosen = chosen_dir(request.save_dir.as_deref())?;
        let category = Category::for_media(options.quality);
        let state = match request.start_mode {
            StartMode::Now => DownloadState::Queued,
            StartMode::Paused => DownloadState::Paused,
        };
        let record = StoredDownload {
            id: new_id(),
            url,
            page_url: None,
            file_name: None,
            save_dir: save_dir_for(
                &self.settings.main_folder,
                self.settings.sorting,
                chosen,
                category,
            ),
            category,
            kind: DownloadKind::Media(options),
            state,
            failure: None,
            plan: None,
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            // yt-dlp reprend ses fichiers de travail : une pause garde la progression.
            ranges: RangeSupport::Supported,
            validators: Validators::default(),
            attempts: 0,
            created_at: now_millis(),
            completed_at: None,
            partial_file: None,
            sort_root: None,
        };
        let index = self.push(Entry::new(record)).await?;
        self.emit(BackendEvent::DownloadAdded {
            download: self.snapshot(index)?,
        });
        self.fill_queue();
        self.snapshot(index)
    }

    /// `analyzeMedia` : réponse depuis le cache, sinon analyse (après l'installation des outils
    /// s'il le faut) sur une tâche à part ; l'acteur ne l'attend pas.
    pub(super) fn analyze(&mut self, request: &AnalyzeRequest, reply: Reply<api::MediaInfo>) {
        let Some(report) = self.runner.tools() else {
            return answer(reply, Err(unavailable(UNSUPPORTED)));
        };
        let url = match parse_url(&request.url) {
            Ok((url, _)) => url,
            Err(error) => return answer(reply, Err(error)),
        };
        let scope = match request.scope {
            api::AnalysisScope::Single => Scope::Single,
            api::AnalysisScope::Playlist => Scope::Playlist,
        };
        let cookies = self.settings.cookies_from_browser;
        let key = (url.as_str().to_owned(), scope, cookies.is_some());
        if let Some(analysis) = self.media.cached(&key) {
            let info = media_info_to_api(&analysis, self.settings.media_compatibility);
            return answer(reply, Ok(info));
        }
        // Même page déjà en cours d'analyse (anticipée, ou autre fenêtre) : on attend celle-là.
        let Some(reply) = self.media.join(&key, reply) else {
            return;
        };
        if self.media.analyses >= MAX_PENDING_ANALYSES {
            return answer(
                reply,
                Err(ApiError::new(ErrorCode::Busy, TOO_MANY_ANALYSES)),
            );
        }
        let job = AnalyzeJob {
            url,
            scope,
            cookies,
            timeout: self.media.timeout(scope),
        };
        self.media.analyses += 1;
        self.media.running.push((key.clone(), Vec::new()));
        if report.paths().is_none() {
            self.media
                .waiters
                .push(ToolsWaiter::Analyze(job, key, reply));
            self.ensure_install();
            return;
        }
        self.spawn_analysis(job, key, Some(reply));
    }

    /// Analyse anticipée (NEW-09) : le navigateur montre une page vidéo ; le résultat attend dans
    /// le cache le clic de l'utilisateur. Sans cookies, jamais vers le réseau local (T31), jamais
    /// d'installation des outils, et seulement si une place d'analyse est libre.
    pub(super) fn prepare(&mut self, url: &str) {
        let Ok((url, _)) = parse_url(url) else {
            return;
        };
        let ready = self
            .runner
            .tools()
            .as_ref()
            .and_then(ToolsReport::paths)
            .is_some();
        if !ready || url.is_local_network() || self.media.analyses >= MAX_RUNNING_ANALYSES {
            return;
        }
        let key = (url.as_str().to_owned(), Scope::Single, false);
        if self.media.cached(&key).is_some()
            || self
                .media
                .running
                .iter()
                .any(|(running, _)| *running == key)
        {
            return;
        }
        self.media.analyses += 1;
        self.media.running.push((key.clone(), Vec::new()));
        let job = AnalyzeJob {
            url,
            scope: Scope::Single,
            cookies: None,
            timeout: self.media.timeout(Scope::Single),
        };
        self.spawn_analysis(job, key, None);
    }

    fn spawn_analysis(&self, job: AnalyzeJob, key: CacheKey, reply: Option<Reply<api::MediaInfo>>) {
        let permits = Arc::clone(&self.media.permits);
        let run = self.runner.analyze(job, self.media.stop.child_token());
        let internal = self.internal.clone();
        tokio::spawn(async move {
            // Le futur de l'exécuteur ne fait rien avant d'être attendu : il attend sa place.
            let result = match permits.acquire_owned().await {
                Ok(_permit) => run.await,
                Err(_) => Err(MediaFailure::cancelled()),
            };
            let _ = internal.send(Internal::Analyzed { key, result, reply });
        });
    }

    pub(super) fn on_analyzed(
        &mut self,
        key: CacheKey,
        result: Result<Analysis, MediaFailure>,
        reply: Option<Reply<api::MediaInfo>>,
    ) {
        self.media.analyses = self.media.analyses.saturating_sub(1);
        let replies = reply.into_iter().chain(self.media.finished(&key));
        match result {
            Ok(analysis) => {
                self.media.proven = true;
                let info = media_info_to_api(&analysis, self.settings.media_compatibility);
                self.media.remember(key, analysis);
                for reply in replies {
                    answer(reply, Ok(info.clone()));
                }
            }
            Err(failure) => {
                let error = api_error_of(&failure);
                for reply in replies {
                    answer(reply, Err(error.clone()));
                }
            }
        }
    }

    /// `getToolsStatus`.
    pub(super) fn tools_status(&self) -> api::ToolsStatus {
        let Some(report) = self.runner.tools() else {
            return api::ToolsStatus {
                components: Tool::ALL
                    .iter()
                    .map(|tool| api::ToolStatus {
                        name: tool.name().to_owned(),
                        state: api::ToolState::Missing,
                        version: None,
                    })
                    .collect(),
            };
        };
        let installing = self.media.installing.is_some();
        api::ToolsStatus {
            components: report
                .states
                .iter()
                .map(|(tool, state)| {
                    let (state, version) = match state {
                        ToolState::Missing if installing && report.installable.contains(tool) => {
                            (api::ToolState::Installing, None)
                        }
                        ToolState::Missing => (api::ToolState::Missing, None),
                        ToolState::Available {
                            source: Source::System,
                            ..
                        } => (api::ToolState::Installed, Some("système".to_owned())),
                        ToolState::Available { version, .. } => {
                            (api::ToolState::Installed, version.clone())
                        }
                    };
                    api::ToolStatus {
                        name: tool.name().to_owned(),
                        state,
                        version,
                    }
                })
                .collect(),
        }
    }

    /// `installTools` : répond quand les outils sont là (ou que l'installation a échoué).
    pub(super) fn install_tools(&mut self, reply: Reply<()>) {
        let Some(report) = self.runner.tools() else {
            return answer(reply, Err(unavailable(UNSUPPORTED)));
        };
        if report.installable.is_empty() {
            return answer(reply, install_outcome(&report));
        }
        self.media.waiters.push(ToolsWaiter::Install(reply));
        self.ensure_install();
    }

    /// Lance l'installation si elle ne tourne pas déjà.
    fn ensure_install(&mut self) {
        if self.media.installing.is_some() || self.closing {
            return;
        }
        let cancel = CancellationToken::new();
        self.media.installing = Some(cancel.clone());
        let (progress, mut received) = mpsc::unbounded_channel();
        let run = self.runner.install_tools(progress, cancel);
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let forward = async {
                while let Some(step) = received.recv().await {
                    let _ = internal.send(Internal::ToolsProgress(step));
                }
            };
            let (result, ()) = tokio::join!(run, forward);
            let _ = internal.send(Internal::ToolsInstalled(result));
        });
    }

    pub(super) fn on_tools_progress(&self, step: InstallProgress) {
        self.emit(BackendEvent::ToolsProgress {
            component: step.tool.name().to_owned(),
            index: u32::try_from(step.index).unwrap_or(u32::MAX),
            count: u32::try_from(step.count).unwrap_or(u32::MAX),
            downloaded: step.downloaded,
            total: Some(step.total),
        });
    }

    /// Installation finie : chaque demandeur repart ou reçoit l'échec.
    pub(super) async fn on_tools_installed(&mut self, result: Result<(), InstallFailure>) {
        self.media.installing = None;
        match &result {
            Ok(()) => tracing::info!("composants vidéo installés"),
            Err(failure) => {
                tracing::warn!(erreur = ?failure.kind, "installation des composants vidéo en échec");
            }
        }
        if self.closing {
            return;
        }
        let waiters = std::mem::take(&mut self.media.waiters);
        let report = self.runner.tools();
        let ready = report.as_ref().and_then(ToolsReport::paths).is_some();
        for waiter in waiters {
            match (waiter, &result) {
                (ToolsWaiter::Install(reply), Ok(())) => {
                    let outcome = report
                        .as_ref()
                        .map_or_else(|| Err(unavailable(UNSUPPORTED)), install_outcome);
                    answer(reply, outcome);
                }
                (ToolsWaiter::Install(reply), Err(failure)) => answer(
                    reply,
                    Err(ApiError::new(ErrorCode::ToolsMissing, &failure.message)),
                ),
                (ToolsWaiter::Analyze(job, key, reply), Ok(())) if ready => {
                    self.spawn_analysis(job, key, Some(reply));
                }
                (ToolsWaiter::Analyze(_, key, reply), outcome) => {
                    self.media.analyses = self.media.analyses.saturating_sub(1);
                    let message = outcome
                        .as_ref()
                        .err()
                        .map_or(TOOLS_MISSING, |failure| failure.message.as_str());
                    let error = ApiError::new(ErrorCode::ToolsMissing, message);
                    for reply in std::iter::once(reply).chain(self.media.finished(&key)) {
                        answer(reply, Err(error.clone()));
                    }
                }
                (ToolsWaiter::Download(id), outcome) => {
                    let Some(index) = self.find(id) else {
                        continue;
                    };
                    let waiting = self.entries.get_mut(index).is_some_and(|entry| {
                        std::mem::take(&mut entry.awaiting_tools)
                            && entry.record.state == DownloadState::Connecting
                    });
                    if !waiting {
                        continue;
                    }
                    match outcome {
                        Ok(()) if ready => {
                            self.launch_media(index);
                            self.changed(index);
                        }
                        Ok(()) => {
                            let failure = Failure::new(ErrorKind::Media, TOOLS_MISSING)
                                .unwrap_or_else(|_| Failure::generic(ErrorKind::Media));
                            self.on_failed(index, ErrorKind::Media, failure).await;
                        }
                        Err(failure) => {
                            let kept = Failure::new(failure.kind, &failure.message)
                                .unwrap_or_else(|_| Failure::generic(failure.kind));
                            self.on_failed(index, failure.kind, kept).await;
                        }
                    }
                }
            }
        }
        self.fill_queue();
    }

    /// Lance le transfert d'une vidéo ; sans outils, il attend leur installation.
    pub(super) fn launch_media(&mut self, index: usize) {
        let tools = self.runner.tools();
        let ready = tools.as_ref().and_then(ToolsReport::paths).is_some();
        let Some(job) = self
            .entries
            .get(index)
            .and_then(|entry| entry.media_job(&self.settings, self.temp.as_ref()))
        else {
            return;
        };
        let id = job.id;
        if !ready && tools.is_some() {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.awaiting_tools = true;
            }
            self.media.waiters.push(ToolsWaiter::Download(id));
            self.ensure_install();
            return;
        }
        let cancel = CancellationToken::new();
        let (updates, mut received) = mpsc::unbounded_channel();
        tracing::info!(id = %id, adresse = %job.url.redacted(), "vidéo lancée");
        // Sans outils pris en charge, l'exécuteur répond tout de suite par un échec expliqué.
        let run = self.runner.run_media(job, updates, cancel.clone());
        if let Some(entry) = self.entries.get_mut(index) {
            entry.running = Some(Running {
                cancel,
                stopping: false,
            });
            entry.live = entry.durable();
            entry.meter.clear();
            entry.media_phase = None;
        }
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let forward = async {
                while let Some(update) = received.recv().await {
                    let _ = internal.send(Internal::Media(id, update));
                }
            };
            let (result, ()) = tokio::join!(run, forward);
            let _ = internal.send(Internal::MediaDone(id, result));
        });
    }

    pub(super) async fn on_media_update(&mut self, id: DownloadId, update: MediaUpdate) {
        let Some(index) = self.find(id) else {
            return;
        };
        let now = Instant::now();
        let mut started = false;
        let mut phase_changed = false;
        let mut save = None;
        if let Some(entry) = self.entries.get_mut(index) {
            let before = entry.durable();
            entry.live = update.downloaded;
            entry.meter.record(now, update.downloaded);
            if update.total.is_some() {
                entry.record.announced_size = update.total.map(ByteCount::new);
            }
            phase_changed = entry.media_phase != update.phase;
            entry.media_phase = update.phase;
            if let Some(title) = update.title {
                entry.media_title = Some(title);
            }
            started = update.started && entry.record.state == DownloadState::Connecting;
            let due = entry
                .last_saved
                .is_none_or(|at| now.duration_since(at) >= SAVE_EVERY);
            if due && update.downloaded > before {
                // Progrès : le compte des échecs consécutifs sans progrès repart de zéro (ERR-04).
                entry.record.downloaded_without_plan = ByteCount::new(update.downloaded);
                entry.record.attempts = 0;
                entry.last_saved = Some(now);
                let stored = entry.stored();
                save = Some(Progress {
                    id: stored.id,
                    state: stored.state,
                    plan: None,
                    downloaded_without_plan: stored.downloaded_without_plan,
                    announced_size: stored.announced_size,
                    attempts: stored.attempts,
                });
            }
        }
        if let Some(progress) = save {
            self.handle.save_progress(progress);
        }
        if started && self.transition(index, DownloadEvent::ProbeSucceeded) {
            // Base indisponible : l'état en mémoire reste juste, le prochain enregistrement rattrape.
            let _ = self.save(index).await;
            self.changed(index);
        } else if phase_changed {
            self.changed(index);
        }
    }

    pub(super) async fn on_media_done(
        &mut self,
        id: DownloadId,
        result: Result<Finished, MediaFailure>,
    ) {
        if let Some(leaving) = self.leaving.remove(&id) {
            let mut doomed = leaving.partials;
            if let (Ok(finished), true) = (&result, leaving.delete_completed) {
                doomed.push(finished.path.clone());
            }
            super::commands::delete_files(doomed);
            if let Some((dir, stem)) = leaving.work {
                remove_work_files(dir, stem);
            }
            return;
        }
        let Some(index) = self.find(id) else {
            return;
        };
        let mut stopping = false;
        if let Some(entry) = self.entries.get_mut(index) {
            stopping = entry.running.take().is_some_and(|running| running.stopping);
            entry.meter.clear();
            entry.media_phase = None;
            if let Ok(finished) = &result {
                // yt-dlp a déjà donné son nom définitif au fichier ; sa taille remplace
                // l'estimation annoncée pendant le transfert (recette du 2026-12-01 : "93 %" et
                // 37,6 Mo affichés pour un fichier fini de 36,7 Mo).
                entry.engine_name = Some(finished.file_name.clone());
                entry.record.announced_size = Some(finished.size);
            }
            entry.live = entry.durable();
        }
        match result {
            Ok(finished) => self.on_finished(index, finished).await,
            // Pause, retrait ou fermeture : rien à signaler, yt-dlp reprendra ses fichiers.
            Err(_) if stopping => {}
            Err(failure) if failure.kind == ErrorKind::Cancelled => {}
            Err(failure) => {
                self.on_failed(index, failure.kind, failure_record(&failure))
                    .await;
            }
        }
        self.fill_queue();
    }
}

/// Fin de `installTools` : prêt, ou ffmpeg du système à installer (Linux).
fn install_outcome(report: &ToolsReport) -> Result<(), ApiError> {
    if report.system_missing() {
        return Err(ApiError::new(ErrorCode::ToolsMissing, SYSTEM_FFMPEG));
    }
    Ok(())
}

/// Retire les fichiers de travail de yt-dlp d'un téléchargement, sans attendre.
pub(super) fn remove_work_files(dir: std::path::PathBuf, stem: String) {
    tokio::task::spawn_blocking(move || {
        tresse_media::leftovers::remove_work_files(&dir, &stem);
    });
}

/// Fichiers de travail d'un téléchargement vidéo : dossier et nom technique.
pub(super) fn work_of(
    entry: &Entry,
    temp: Option<&SaveDir>,
) -> Option<(std::path::PathBuf, String)> {
    matches!(entry.record.kind, DownloadKind::Media(_)).then(|| {
        (
            temp.unwrap_or(&entry.record.save_dir)
                .as_path()
                .to_path_buf(),
            work_stem(entry.record.id),
        )
    })
}

/// Durée en secondes entières.
pub(super) fn whole_seconds(seconds: f64) -> Option<u64> {
    if !(0.0..1e12).contains(&seconds) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "durée finie, positive et bornée vérifiée juste avant"
    )]
    Some(seconds.round() as u64)
}

#[cfg(test)]
pub(super) fn report(ready: bool) -> ToolsReport {
    use std::path::PathBuf;
    let state = |tool: Tool| {
        if ready {
            ToolState::Available {
                path: PathBuf::from(format!("/outils/{}", tool.name())),
                version: Some("1".to_owned()),
                source: Source::Managed,
            }
        } else {
            ToolState::Missing
        }
    };
    ToolsReport {
        states: Tool::ALL.map(|tool| (tool, state(tool))),
        installable: if ready {
            Vec::new()
        } else {
            Tool::ALL.to_vec()
        },
    }
}
