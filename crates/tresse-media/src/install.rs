//! Installation vérifiée des outils (T5.1, NEW-11, NEW-12).
//!
//! Pour chaque outil manquant :
//! 1. téléchargement de la version épinglée par le moteur HTTP de Tresse, dans un dossier
//!    temporaire (taille annoncée par le serveur et octets reçus bornés par la taille épinglée) ;
//! 2. taille et SHA-256 vérifiés AVANT toute extraction : un fichier différent est supprimé ;
//! 3. extraction bornée dans un dossier neuf : aucune entrée hors du dossier (chemin absolu, `..`),
//!    aucun lien symbolique, nombre d'entrées et octets écrits limités, seules les entrées utiles
//!    extraites ;
//! 4. renommage du dossier à sa place définitive (`<outils>/<outil>-<version>`), puis retrait des
//!    anciennes versions.
//!
//! Jamais de `yt-dlp -U` : une nouvelle version de yt-dlp passe par `cargo xtask update-tools`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use sha2::Digest;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tresse_core::{ConnectionCount, DownloadId, FileName, SaveDir};
use tresse_engine::{Engine, EngineError, Job, OriginNote, RequestContext, Update};

use crate::checksums::Sha256;
use crate::tools::{Asset, Manifest, Pinned, Platform, Tool, ToolsDir, missing};

/// Connexions par fichier d'outil.
const CONNECTIONS: u8 = 4;

/// Limites d'extraction d'une archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Entrées de l'archive au plus (toutes, extraites ou non).
    pub max_entries: usize,
    /// Octets écrits au plus pour une entrée.
    pub max_entry_bytes: u64,
    /// Octets écrits au plus pour toute l'archive.
    pub max_total_bytes: u64,
}

impl Limits {
    /// Limites des archives d'outils : l'archive de ffmpeg compte un millier d'entrées et environ
    /// 200 Mio de programmes.
    pub const TOOLS: Self = Self {
        max_entries: 20_000,
        max_entry_bytes: 512 * 1024 * 1024,
        max_total_bytes: 1024 * 1024 * 1024,
    };
}

/// Avancement d'une installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallProgress {
    /// Outil en cours.
    pub tool: Tool,
    /// Rang (à partir de 1).
    pub index: usize,
    /// Nombre d'outils à installer.
    pub count: usize,
    /// Octets reçus.
    pub downloaded: u64,
    /// Taille du fichier.
    pub total: u64,
}

/// Échec d'une installation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InstallError {
    /// Aucun outil épinglé pour ce système.
    #[error("aucun outil épinglé pour ce système")]
    UnsupportedPlatform,
    /// Téléchargement impossible.
    #[error("téléchargement de {tool} impossible")]
    Download {
        /// Outil.
        tool: &'static str,
        /// Cause.
        #[source]
        source: EngineError,
    },
    /// Taille différente de la taille épinglée.
    #[error("taille de {tool} différente de celle épinglée")]
    SizeMismatch {
        /// Outil.
        tool: &'static str,
    },
    /// Empreinte différente de l'empreinte épinglée.
    #[error("empreinte de {tool} différente de celle épinglée")]
    HashMismatch {
        /// Outil.
        tool: &'static str,
    },
    /// Archive illisible.
    #[error("archive de {tool} illisible")]
    Archive {
        /// Outil.
        tool: &'static str,
    },
    /// Entrée qui sortirait du dossier, ou lien symbolique.
    #[error("archive de {tool} refusée : entrée hors du dossier")]
    UnsafeArchive {
        /// Outil.
        tool: &'static str,
    },
    /// Archive au-delà des limites.
    #[error("archive de {tool} trop volumineuse")]
    ArchiveTooLarge {
        /// Outil.
        tool: &'static str,
    },
    /// Programme absent de l'archive.
    #[error("{file} absent de l'archive de {tool}")]
    MissingFile {
        /// Outil.
        tool: &'static str,
        /// Programme attendu.
        file: &'static str,
    },
    /// Installation arrêtée (fermeture de l'application).
    #[error("installation arrêtée")]
    Cancelled,
    /// Écriture impossible dans le dossier des outils.
    #[error("écriture dans le dossier des outils impossible")]
    Io(#[from] io::Error),
}

impl InstallError {
    /// Message en français, prêt à afficher (aucun détail interne).
    pub fn user_message(&self) -> String {
        match self {
            Self::UnsupportedPlatform => {
                "Les composants vidéo ne sont pas disponibles pour ce système.".to_owned()
            }
            Self::Download { tool, .. } => format!(
                "Téléchargement de {tool} impossible : vérifiez votre connexion Internet, puis \
                 réessayez."
            ),
            Self::SizeMismatch { tool } | Self::HashMismatch { tool } => format!(
                "Le fichier reçu pour {tool} ne correspond pas à la version vérifiée : installation \
                 annulée (fichier abîmé ou modifié en route). Réessayez plus tard."
            ),
            Self::Archive { tool }
            | Self::UnsafeArchive { tool }
            | Self::ArchiveTooLarge { tool }
            | Self::MissingFile { tool, .. } => {
                format!("L'archive de {tool} est inattendue : installation annulée.")
            }
            Self::Cancelled => "Installation des composants vidéo arrêtée.".to_owned(),
            Self::Io(_) => "Écriture impossible dans le dossier des composants vidéo : vérifiez \
                            l'espace disque."
                .to_owned(),
        }
    }
}

/// Installe les outils manquants, un par un, en signalant l'avancement.
pub async fn install_missing(
    engine: &Engine,
    dir: &ToolsDir,
    manifest: &Manifest,
    platform: Platform,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<(), InstallError> {
    let todo = missing(dir, manifest, platform);
    let count = todo.len();
    for (rank, tool) in todo.into_iter().enumerate() {
        let pinned = manifest.pinned(tool);
        let asset = pinned
            .asset(platform)
            .ok_or(InstallError::UnsupportedPlatform)?;
        let step = Step {
            tool,
            pinned,
            asset,
            platform,
            index: rank + 1,
            count,
        };
        install_one(engine, dir, &step, progress, cancel).await?;
    }
    Ok(())
}

/// Un outil à installer.
struct Step<'a> {
    tool: Tool,
    pinned: &'a Pinned,
    asset: &'a Asset,
    platform: Platform,
    index: usize,
    count: usize,
}

async fn install_one(
    engine: &Engine,
    dir: &ToolsDir,
    step: &Step<'_>,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<(), InstallError> {
    let root = dir.root().to_path_buf();
    let staging = root.join(format!(".telechargement-{}", unique()));
    blocking({
        let staging = staging.clone();
        move || fs::create_dir_all(&staging)
    })
    .await?;
    let result = download_and_install(engine, dir, step, &staging, progress, cancel).await;
    // Le dossier temporaire part dans tous les cas (fichier refusé compris).
    let _ = blocking(move || fs::remove_dir_all(&staging)).await;
    result
}

async fn download_and_install(
    engine: &Engine,
    dir: &ToolsDir,
    step: &Step<'_>,
    staging: &Path,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<(), InstallError> {
    let tool = step.tool.name();
    let downloaded = download(engine, step, staging, progress, cancel).await?;

    // Vérification complète avant d'ouvrir l'archive (NEW-11).
    let expected = (step.asset.size, step.asset.sha256);
    let (size, sha256) = blocking({
        let downloaded = downloaded.clone();
        move || hash_file(&downloaded)
    })
    .await?;
    if size != expected.0 {
        return Err(InstallError::SizeMismatch { tool });
    }
    if sha256 != expected.1 {
        return Err(InstallError::HashMismatch { tool });
    }

    let final_dir = dir.install_dir(step.tool, step.pinned);
    let partial = dir
        .root()
        .join(format!(".{}.{}", final_name(&final_dir), unique()));
    let executable = step.tool.executable(step.platform);
    let zip = step.asset.is_zip();
    let tool_kind = step.tool;
    let prepared = blocking({
        let partial = partial.clone();
        move || -> Result<(), InstallError> {
            fs::create_dir_all(&partial)?;
            if zip {
                extract(&downloaded, &partial, Limits::TOOLS, |path| {
                    select(tool_kind, executable, path)
                })
                .map_err(|error| error.for_tool(tool))?;
            } else {
                fs::rename(&downloaded, partial.join(executable))?;
                remove_mark_of_the_web(&partial.join(executable));
            }
            let program = partial.join(executable);
            if !program.is_file() {
                return Err(InstallError::MissingFile {
                    tool,
                    file: executable,
                });
            }
            #[cfg(unix)]
            make_executable(&program)?;
            Ok(())
        }
    })
    .await;
    let installed = match prepared {
        Ok(()) => {
            blocking({
                let partial = partial.clone();
                move || place(&partial, &final_dir)
            })
            .await
        }
        Err(error) => Err(error),
    };
    if installed.is_err() {
        let _ = blocking(move || fs::remove_dir_all(&partial)).await;
    }
    installed?;
    let root = dir.root().to_path_buf();
    let keep = dir.install_dir(step.tool, step.pinned);
    let prefix = ToolsDir::version_prefix(step.tool);
    let _ = blocking(move || {
        remove_old_versions(&root, &prefix, &keep);
        Ok::<(), InstallError>(())
    })
    .await;
    Ok(())
}

/// Télécharge le fichier épinglé ; arrête dès que le serveur annonce ou envoie plus que prévu.
async fn download(
    engine: &Engine,
    step: &Step<'_>,
    staging: &Path,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<PathBuf, InstallError> {
    let tool = step.tool.name();
    let expected = step.asset.size;
    let job = Job {
        id: random_id(),
        request: RequestContext::new(step.asset.url.clone()),
        save_dir: SaveDir::new(staging)
            .map_err(|_| InstallError::Io(io::ErrorKind::InvalidInput.into()))?,
        work_dir: None,
        file_name: Some(step.asset.file_name.clone()),
        connections: ConnectionCount::new(CONNECTIONS).unwrap_or(ConnectionCount::DEFAULT),
        resume: None,
        // Programme vérifié par son empreinte : aucune adresse d'origine à garder.
        origin: OriginNote::MarkOnly,
    };
    let report = |downloaded: u64| {
        progress(InstallProgress {
            tool: step.tool,
            index: step.index,
            count: step.count,
            downloaded,
            total: expected,
        });
    };
    report(0);
    let halt = cancel.child_token();
    let (updates, mut received) = mpsc::unbounded_channel();
    let run = engine.run(job, &updates, &halt);
    tokio::pin!(run);
    let mut oversized = false;
    let result = loop {
        tokio::select! {
            result = &mut run => break result,
            Some(update) = received.recv() => {
                match update {
                    Update::Started { remote, .. } => {
                        if remote.size.is_some_and(|size| size.get() != expected) {
                            oversized = true;
                            halt.cancel();
                        }
                    }
                    Update::Live { received } => {
                        if received.get() > expected {
                            oversized = true;
                            halt.cancel();
                        } else {
                            report(received.get());
                        }
                    }
                    Update::Progress { .. } => {}
                }
            }
        }
    };
    if oversized {
        return Err(InstallError::SizeMismatch { tool });
    }
    if cancel.is_cancelled() {
        return Err(InstallError::Cancelled);
    }
    let finished = result.map_err(|source| InstallError::Download { tool, source })?;
    report(finished.size.get());
    Ok(finished.path)
}

/// Entrée à extraire et son nom dans le dossier installé : pour Deno, son programme ; pour ffmpeg,
/// le contenu de `bin` sauf le lecteur `ffplay`.
fn select(tool: Tool, executable: &str, path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let keep = match tool {
        Tool::Deno => name.eq_ignore_ascii_case(executable),
        Tool::Ffmpeg => {
            let in_bin = path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|parent| parent.eq_ignore_ascii_case("bin"));
            in_bin && !name.to_ascii_lowercase().starts_with("ffplay")
        }
        Tool::YtDlp => false,
    };
    keep.then(|| name.to_owned())
}

/// Erreur d'extraction, avant d'être rattachée à un outil.
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// Archive illisible.
    #[error("archive illisible")]
    Unreadable,
    /// Entrée hors du dossier ou lien symbolique.
    #[error("entrée hors du dossier")]
    Unsafe,
    /// Au-delà des limites.
    #[error("archive trop volumineuse")]
    TooLarge,
    /// Écriture impossible.
    #[error("écriture impossible")]
    Io(#[from] io::Error),
}

impl ExtractError {
    fn for_tool(self, tool: &'static str) -> InstallError {
        match self {
            Self::Unreadable => InstallError::Archive { tool },
            Self::Unsafe => InstallError::UnsafeArchive { tool },
            Self::TooLarge => InstallError::ArchiveTooLarge { tool },
            Self::Io(error) => InstallError::Io(error),
        }
    }
}

/// Extrait d'une archive zip les entrées choisies par `select` (qui reçoit le chemin relatif de
/// l'entrée et renvoie le nom à écrire), à plat dans `destination`, sans jamais écraser un fichier.
///
/// Toute entrée hors du dossier (chemin absolu, `..`) ou lien symbolique fait refuser l'archive
/// entière (NEW-12), même si elle n'aurait pas été extraite. Les octets écrits sont comptés
/// pendant la copie : une taille annoncée fausse ne contourne pas les limites. Renvoie les noms
/// écrits.
pub fn extract(
    archive: &Path,
    destination: &Path,
    limits: Limits,
    select: impl Fn(&Path) -> Option<String>,
) -> Result<Vec<String>, ExtractError> {
    let file = File::open(archive)?;
    let mut zip =
        zip::ZipArchive::new(BufReader::new(file)).map_err(|_| ExtractError::Unreadable)?;
    if zip.len() > limits.max_entries {
        return Err(ExtractError::TooLarge);
    }
    let mut written = Vec::new();
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|_| ExtractError::Unreadable)?;
        // zip ramène un nom absolu dans le dossier ; Tresse refuse l'archive entière.
        let plain = entry
            .name()
            .map_err(|_| ExtractError::Unreadable)
            .map(|name| is_plain_relative(&name))?;
        if !plain {
            return Err(ExtractError::Unsafe);
        }
        let Some(path) = entry.enclosed_name() else {
            return Err(ExtractError::Unsafe);
        };
        if entry.is_symlink() {
            return Err(ExtractError::Unsafe);
        }
        if entry.is_dir() {
            continue;
        }
        let Some(name) = select(&path) else {
            continue;
        };
        if FileName::new(&name).is_err() {
            return Err(ExtractError::Unsafe);
        }
        let budget = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total));
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination.join(&name))?;
        let copied = io::copy(&mut (&mut entry).take(budget.saturating_add(1)), &mut out)?;
        if copied > budget {
            return Err(ExtractError::TooLarge);
        }
        total = total.saturating_add(copied);
        written.push(name);
    }
    Ok(written)
}

/// Nom d'entrée relatif simple : ni racine (`/`, `\\`), ni lecteur (`C:`), ni `..`, ni octet nul.
fn is_plain_relative(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '\\'])
        && name.as_bytes().get(1) != Some(&b':')
        && !name.contains('\0')
        && !name.split(['/', '\\']).any(|part| part == "..")
}

/// Taille et SHA-256 d'un fichier, lu par blocs.
fn hash_file(path: &Path) -> Result<(u64, Sha256), InstallError> {
    let mut file = BufReader::with_capacity(1024 * 1024, File::open(path)?);
    let mut hasher = sha2::Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut size = 0_u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(buffer.get(..read).unwrap_or_default());
        size = size.saturating_add(read as u64);
    }
    Ok((size, Sha256::from_bytes(hasher.finalize().into())))
}

/// Pose le dossier rempli à sa place ; si une autre installation l'a déjà posé, garde le sien.
fn place(partial: &Path, final_dir: &Path) -> Result<(), InstallError> {
    if final_dir.is_dir() {
        fs::remove_dir_all(partial)?;
        return Ok(());
    }
    fs::rename(partial, final_dir)?;
    Ok(())
}

/// Retire les autres versions d'un outil (best effort : un programme encore ouvert sous Windows
/// reste jusqu'à la prochaine installation).
fn remove_old_versions(root: &Path, prefix: &str, keep: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_old_version = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(prefix))
            .is_some_and(crate::tools::is_safe_version);
        if is_old_version && path != keep && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn final_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("outil")
        .to_owned()
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// Le moteur marque les fichiers téléchargés (Mark-of-the-Web, Windows) ; l'exécutable vérifié
/// par son empreinte n'en a plus besoin.
#[cfg(windows)]
fn remove_mark_of_the_web(path: &Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let _ = fs::remove_file(PathBuf::from(stream));
}

#[cfg(not(windows))]
fn remove_mark_of_the_web(_path: &Path) {}

fn random_id() -> DownloadId {
    loop {
        // Un UUID v4 n'est jamais nul : la boucle ne tourne qu'une fois.
        if let Ok(id) = DownloadId::from_uuid(uuid::Uuid::new_v4()) {
            return id;
        }
    }
}

fn unique() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Exécute une opération de fichiers hors des fils de Tokio.
async fn blocking<T, E>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, InstallError>
where
    T: Send + 'static,
    E: Into<InstallError> + Send + 'static,
{
    tokio::task::spawn_blocking(move || work().map_err(Into::into))
        .await
        .map_err(|_| InstallError::Io(io::Error::other("tâche interrompue")))?
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::{Path, PathBuf};

    use super::{ExtractError, Limits, extract, select};
    use crate::tools::Tool;

    fn zip_file(dir: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join("archive.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, content) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    fn replace_all(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        let mut rest = bytes;
        while let Some(at) = rest.windows(from.len()).position(|window| window == from) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(to);
            rest = &rest[at + from.len()..];
        }
        out.extend_from_slice(rest);
        out
    }

    fn everything(path: &Path) -> Option<String> {
        path.file_name()?.to_str().map(str::to_owned)
    }

    #[test]
    fn new_12_an_entry_outside_the_directory_refuses_the_whole_archive() {
        for evil in ["../evil", "bin/../../evil", "/tmp/evil"] {
            let work = tempfile::tempdir().unwrap();
            let destination = work.path().join("dest");
            std::fs::create_dir(&destination).unwrap();
            // L'écriture de zip normalise un nom absolu : il est forgé dans les octets (même
            // longueur, dans l'en-tête local et dans le répertoire central).
            let placeholder = "x".repeat(evil.len());
            let archive = zip_file(work.path(), &[("deno", b"ok"), (&placeholder, b"x")]);
            let bytes = std::fs::read(&archive).unwrap();
            let forged = replace_all(&bytes, placeholder.as_bytes(), evil.as_bytes());
            std::fs::write(&archive, forged).unwrap();

            let result = extract(&archive, &destination, Limits::TOOLS, everything);

            assert!(
                matches!(result, Err(ExtractError::Unsafe)),
                "{evil}: {result:?}"
            );
            assert!(!work.path().join("evil").exists(), "{evil}");
        }
    }

    #[test]
    fn new_12_a_symbolic_link_entry_refuses_the_archive() {
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("archive.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        writer
            .add_symlink(
                "deno",
                "/etc/passwd",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.finish().unwrap();

        let result = extract(&path, work.path(), Limits::TOOLS, everything);
        assert!(matches!(result, Err(ExtractError::Unsafe)), "{result:?}");
    }

    #[test]
    fn new_12_an_archive_beyond_the_limits_is_refused() {
        let work = tempfile::tempdir().unwrap();
        let archive = zip_file(work.path(), &[("a", &[1; 10]), ("b", &[2; 10])]);
        let cases = [
            Limits {
                max_entries: 1,
                ..Limits::TOOLS
            },
            Limits {
                max_entry_bytes: 9,
                ..Limits::TOOLS
            },
            Limits {
                max_total_bytes: 15,
                ..Limits::TOOLS
            },
        ];
        for (rank, limits) in cases.into_iter().enumerate() {
            let destination = work.path().join(format!("dest{rank}"));
            std::fs::create_dir(&destination).unwrap();
            let result = extract(&archive, &destination, limits, everything);
            assert!(matches!(result, Err(ExtractError::TooLarge)), "{limits:?}");
        }
        let destination = work.path().join("ok");
        std::fs::create_dir(&destination).unwrap();
        let limits = Limits {
            max_entries: 2,
            max_entry_bytes: 10,
            max_total_bytes: 20,
        };
        assert_eq!(
            extract(&archive, &destination, limits, everything).unwrap(),
            ["a", "b"]
        );
    }

    #[test]
    fn only_the_needed_programs_are_extracted() {
        let work = tempfile::tempdir().unwrap();
        let archive = zip_file(
            work.path(),
            &[
                ("ffmpeg-N/bin/ffmpeg.exe", b"1"),
                ("ffmpeg-N/bin/ffprobe.exe", b"2"),
                ("ffmpeg-N/bin/avcodec-62.dll", b"3"),
                ("ffmpeg-N/bin/ffplay.exe", b"4"),
                ("ffmpeg-N/doc/ffmpeg.html", b"5"),
                ("ffmpeg-N/include/libavcodec/avcodec.h", b"6"),
                ("ffmpeg-N/LICENSE.txt", b"7"),
            ],
        );
        let destination = work.path().join("ffmpeg");
        std::fs::create_dir(&destination).unwrap();
        let written = extract(&archive, &destination, Limits::TOOLS, |path| {
            select(Tool::Ffmpeg, "ffmpeg.exe", path)
        })
        .unwrap();
        assert_eq!(written, ["ffmpeg.exe", "ffprobe.exe", "avcodec-62.dll"]);

        let deno = zip_file(work.path(), &[("deno.exe", b"d"), ("README.md", b"r")]);
        let destination = work.path().join("deno");
        std::fs::create_dir(&destination).unwrap();
        let written = extract(&deno, &destination, Limits::TOOLS, |path| {
            select(Tool::Deno, "deno.exe", path)
        })
        .unwrap();
        assert_eq!(written, ["deno.exe"]);
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let work = tempfile::tempdir().unwrap();
        let archive = zip_file(work.path(), &[("a/deno", b"1"), ("b/deno", b"2")]);
        let destination = work.path().join("dest");
        std::fs::create_dir(&destination).unwrap();
        let result = extract(&archive, &destination, Limits::TOOLS, everything);
        assert!(matches!(result, Err(ExtractError::Io(_))), "{result:?}");
        assert_eq!(std::fs::read(destination.join("deno")).unwrap(), b"1");
    }

    #[test]
    fn a_damaged_archive_is_unreadable() {
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("faux.zip");
        std::fs::write(&path, b"pas une archive").unwrap();
        let result = extract(&path, work.path(), Limits::TOOLS, everything);
        assert!(
            matches!(result, Err(ExtractError::Unreadable)),
            "{result:?}"
        );
    }
}
