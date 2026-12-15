//! Import unique des données d'IDM-REA (`%LOCALAPPDATA%\DownloadManager`, T1.7).
//!
//! Lecture seule, bornée à 50 Mio par fichier, entrée par entrée : une entrée illisible est ignorée
//! et signalée sans arrêter l'import. Les cookies (en-têtes `Cookie`) ne sont jamais importés ;
//! `torrents.json` est ignoré (ADR-0009) et signalé. Aucun fichier n'est déplacé ni modifié.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;
use tresse_core::{
    ByteCount, ByteRange, Category, Compatibility, CookieBrowser, Cookies, DownloadId,
    DownloadKind, DownloadState, ErrorKind, Failure, FileName, HttpUrl, MediaOptions, MediaQuality,
    RangeSupport, RawSettings, SaveDir, Segment, SegmentPlan, Subtitles,
};

use crate::StoreError;
use crate::records::{Anomaly, StoredDownload, Validators};
use crate::text::Stored;

/// Taille maximale lue pour chaque fichier d'IDM-REA.
pub const MAX_IMPORT_FILE: u64 = 50 * 1024 * 1024;

/// Ce qu'IDM-REA avait enregistré, converti.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdmImport {
    /// Téléchargements lisibles (les actifs reviennent en pause).
    pub downloads: Vec<StoredDownload>,
    /// Réglages, s'il y en avait (à normaliser par le domaine).
    pub settings: Option<RawSettings>,
    /// Ce que l'import a laissé de côté ou corrigé.
    pub report: ImportReport,
}

/// Compte rendu de l'import, à montrer à l'utilisateur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Entrées illisibles, ignorées.
    pub skipped: Vec<Anomaly>,
    /// Noms corrigés pour être valides sous Windows et Linux.
    pub renamed: usize,
    /// Téléchargements dont les cookies n'ont pas été importés.
    pub cookies_dropped: usize,
    /// Fichiers partiels introuvables : ces téléchargements repartiront du début.
    pub partial_missing: usize,
    /// `torrents.json` présent et ignoré (torrents hors v1).
    pub torrents_ignored: bool,
    /// Réglages illisibles (clés).
    pub settings_unreadable: Vec<String>,
}

/// Importe le dossier de données d'IDM-REA. Un dossier sans fichier n'est pas une erreur.
pub fn import_idm_rea(dir: &Path) -> Result<IdmImport, StoreError> {
    let downloads = read_bounded(&dir.join("downloads.json"))?;
    let settings = read_bounded(&dir.join("settings.json"))?;
    let mut import = parse_idm_rea(downloads.as_deref(), settings.as_deref());
    import.report.torrents_ignored = dir.join("torrents.json").is_file();
    Ok(import)
}

/// Convertit le contenu de `downloads.json` et de `settings.json` d'IDM-REA (fichier absent :
/// `None`). N'écrit rien ; regarde seulement si les fichiers partiels nommés existent.
pub fn parse_idm_rea(downloads: Option<&str>, settings_text: Option<&str>) -> IdmImport {
    let mut import = IdmImport::default();
    if let Some(text) = downloads {
        let entries = if let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(text) {
            entries
        } else {
            import.report.skipped.push(Anomaly {
                id: "downloads.json".to_owned(),
                reason: "fichier illisible",
            });
            Vec::new()
        };
        for entry in entries {
            import_download(entry, &mut import);
        }
    }
    if let Some(text) = settings_text {
        match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(fields)) => {
                let (raw, unreadable) = settings(&fields);
                import.settings = Some(raw);
                import.report.settings_unreadable = unreadable;
            }
            _ => import
                .report
                .settings_unreadable
                .push("settings.json".to_owned()),
        }
    }
    import
}

/// Contenu d'un fichier, ou `None` s'il n'existe pas ; refusé au-delà de 50 Mio.
fn read_bounded(path: &Path) -> Result<Option<String>, StoreError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut text = String::new();
    let read = file.take(MAX_IMPORT_FILE + 1).read_to_string(&mut text);
    match read {
        Ok(len) if u64::try_from(len).unwrap_or(u64::MAX) > MAX_IMPORT_FILE => {
            Err(StoreError::ImportTooLarge {
                path: path.to_path_buf(),
            })
        }
        Ok(_) => Ok(Some(text)),
        // Pas en UTF-8 : traité comme un fichier illisible par l'appelant.
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Ok(Some(String::new())),
        Err(error) => Err(error.into()),
    }
}

/// Entrée de `downloads.json` (format de `JsonStore.cs`, noms en `PascalCase`).
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Record {
    id: String,
    url: String,
    save_directory: String,
    created_at: String,
    #[serde(default)]
    headers: Option<HashMap<String, String>>,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    total_size: Option<i64>,
    #[serde(default)]
    supports_ranges: bool,
    #[serde(default, rename = "ETag")]
    etag: Option<String>,
    #[serde(default)]
    last_modified: Option<String>,
    #[serde(default)]
    completed_at: Option<String>,
    status: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    segments: Option<Vec<SegmentRecord>>,
    #[serde(default = "file_kind")]
    kind: String,
    #[serde(default)]
    media: Option<MediaRecord>,
    #[serde(default)]
    media_downloaded: i64,
    #[serde(default)]
    error_kind: Option<String>,
    #[serde(default)]
    partial_path: Option<String>,
    #[serde(default)]
    sort_root: Option<String>,
}

fn file_kind() -> String {
    "File".to_owned()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SegmentRecord {
    start: i64,
    end: i64,
    downloaded: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MediaRecord {
    #[serde(default = "best_quality")]
    quality: String,
    #[serde(default = "yes")]
    compatible: bool,
    #[serde(default)]
    subtitles: bool,
    #[serde(default)]
    title: Option<String>,
}

fn best_quality() -> String {
    "best".to_owned()
}

const fn yes() -> bool {
    true
}

fn import_download(entry: Value, import: &mut IdmImport) {
    let id_text = entry
        .get("Id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(64)
        .collect::<String>();
    let Ok(record) = serde_json::from_value::<Record>(entry) else {
        import.report.skipped.push(Anomaly {
            id: id_text,
            reason: "entrée illisible",
        });
        return;
    };
    match convert(record, &mut import.report) {
        Ok(download) => import.downloads.push(download),
        Err(reason) => import.report.skipped.push(Anomaly {
            id: id_text,
            reason,
        }),
    }
}

fn convert(record: Record, report: &mut ImportReport) -> Result<StoredDownload, &'static str> {
    let id = DownloadId::parse(&record.id).map_err(|_| "identifiant illisible")?;
    let url = HttpUrl::parse(&record.url).map_err(|_| "adresse illisible ou non http(s)")?;
    let save_dir = SaveDir::new(&record.save_directory).map_err(|_| "dossier illisible")?;
    let no_headers = HashMap::new();
    let headers = record.headers.as_ref().unwrap_or(&no_headers);
    if headers.keys().any(|key| key.eq_ignore_ascii_case("cookie")) {
        report.cookies_dropped += 1;
    }
    let page_url = headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("referer"))
        .and_then(|(_, value)| HttpUrl::parse(value).ok());
    let file_name = record.file_name.as_deref().map(|name| {
        let sanitized = FileName::sanitize(name);
        if sanitized.as_str() != name {
            report.renamed += 1;
        }
        sanitized
    });
    let kind = match record.kind.as_str() {
        "File" => DownloadKind::File,
        "Media" => {
            DownloadKind::Media(media(record.media.as_ref()).ok_or("options vidéo illisibles")?)
        }
        _ => return Err("nature inconnue"),
    };
    let category = match &kind {
        DownloadKind::Media(options) => Category::for_media(options.quality),
        _ => file_name
            .as_ref()
            .map_or(Category::Other, Category::from_file_name),
    };
    let error_kind = record
        .error_kind
        .as_deref()
        .map_or(Some(ErrorKind::Content), idm_error_kind)
        .ok_or("nature d'échec inconnue")?;
    // Comme IDM-REA au redémarrage : rien ne repart tout seul.
    let state = match record.status.as_str() {
        "Queued" | "Connecting" | "Downloading" | "Retrying" | "Paused" => DownloadState::Paused,
        "Completed" => DownloadState::Completed,
        "Failed" => DownloadState::Failed(error_kind),
        _ => return Err("état inconnu"),
    };
    // Message trop long ou abîmé : le message générique le remplace, le texte reste en détail.
    let failure = record.error.as_deref().map(|message| {
        Failure::new(error_kind, message)
            .unwrap_or_else(|_| Failure::generic(error_kind).with_server_detail(message))
    });
    let completed = state == DownloadState::Completed;
    let Resume {
        plan,
        downloaded_without_plan,
        partial_file,
    } = resume(&record, file_name.as_ref(), &save_dir, completed, report);
    Ok(StoredDownload {
        id,
        url,
        page_url,
        file_name,
        save_dir,
        category,
        kind,
        state,
        failure,
        plan,
        downloaded_without_plan,
        announced_size: record
            .total_size
            .and_then(|total| u64::try_from(total).ok())
            .filter(|&total| total > 0)
            .map(ByteCount::new),
        ranges: if record.supports_ranges {
            RangeSupport::Supported
        } else {
            RangeSupport::Unsupported
        },
        validators: Validators {
            etag: record.etag.filter(|v| v.len() <= Validators::MAX_LEN),
            last_modified: record
                .last_modified
                .filter(|v| v.len() <= Validators::MAX_LEN),
        },
        attempts: 0,
        created_at: millis(&record.created_at).ok_or("date illisible")?,
        completed_at: record.completed_at.as_deref().and_then(millis),
        partial_file,
        sort_root: if record.file_name.is_none() {
            record.sort_root.and_then(|root| SaveDir::new(root).ok())
        } else {
            None
        },
    })
}

/// Reprise d'un téléchargement importé : plan, octets reçus et fichier partiel.
struct Resume {
    plan: Option<SegmentPlan>,
    downloaded_without_plan: ByteCount,
    partial_file: Option<PathBuf>,
}

/// Garde la progression si le fichier partiel est là ; sinon même découpage, depuis le début.
fn resume(
    record: &Record,
    file_name: Option<&FileName>,
    save_dir: &SaveDir,
    completed: bool,
    report: &mut ImportReport,
) -> Resume {
    let partial_file = record.partial_path.as_ref().map(PathBuf::from).or_else(|| {
        file_name
            .filter(|_| !completed)
            .map(|name| save_dir.as_path().join(format!("{name}.part")))
    });
    let partial_present = partial_file.as_ref().is_some_and(|path| path.is_file());
    let segments = record.segments.as_deref().unwrap_or_default();
    let (plan, downloaded_without_plan) = progress(record.total_size, segments);
    let has_progress = plan
        .as_ref()
        .is_some_and(|p| p.downloaded() > ByteCount::ZERO)
        || downloaded_without_plan > ByteCount::ZERO
        || record.media_downloaded > 0;
    if !completed && has_progress && !partial_present {
        report.partial_missing += 1;
        return Resume {
            plan: fresh_plan(record.total_size, plan.as_ref()),
            downloaded_without_plan: ByteCount::ZERO,
            partial_file: None,
        };
    }
    Resume {
        plan,
        downloaded_without_plan,
        partial_file: partial_file.filter(|_| partial_present && !completed),
    }
}

fn media(record: Option<&MediaRecord>) -> Option<MediaOptions> {
    let record = record?;
    Some(MediaOptions {
        quality: MediaQuality::parse(&record.quality)?,
        compatibility: if record.compatible {
            Compatibility::Compatible
        } else {
            Compatibility::BestQuality
        },
        subtitles: if record.subtitles {
            Subtitles::EmbedFrEn
        } else {
            Subtitles::None
        },
        title: record.title.as_deref().map(FileName::sanitize),
    })
}

fn idm_error_kind(name: &str) -> Option<ErrorKind> {
    Some(match name {
        "Connection" => ErrorKind::Connection,
        "Timeout" => ErrorKind::Timeout,
        "Server" => ErrorKind::Server,
        "Busy" => ErrorKind::Busy,
        "Forbidden" => ErrorKind::Forbidden,
        "NotFound" => ErrorKind::NotFound,
        "Disk" => ErrorKind::Disk,
        "Content" => ErrorKind::Content,
        "Media" => ErrorKind::Media,
        _ => return None,
    })
}

/// Plan relu ; sans taille connue (segment à fin ouverte), seulement les octets reçus.
fn progress(total: Option<i64>, segments: &[SegmentRecord]) -> (Option<SegmentPlan>, ByteCount) {
    let Some(total) = total.and_then(|t| u64::try_from(t).ok()) else {
        let received = segments
            .iter()
            .filter_map(|s| u64::try_from(s.downloaded).ok())
            .fold(0_u64, u64::saturating_add);
        return (None, ByteCount::new(received));
    };
    let parts = segments
        .iter()
        .map(|s| {
            let range =
                ByteRange::new(u64::try_from(s.start).ok()?, u64::try_from(s.end).ok()?).ok()?;
            Segment::with_downloaded(range, ByteCount::new(u64::try_from(s.downloaded).ok()?)).ok()
        })
        .collect::<Option<Vec<_>>>();
    let plan = parts.and_then(|parts| SegmentPlan::new(ByteCount::new(total), parts).ok());
    (plan, ByteCount::ZERO)
}

/// Même découpage, sans progression : reprise depuis le début.
fn fresh_plan(total: Option<i64>, plan: Option<&SegmentPlan>) -> Option<SegmentPlan> {
    let plan = plan?;
    let segments = plan
        .segments()
        .iter()
        .map(|s| Segment::new(s.range()))
        .collect();
    let total = ByteCount::new(u64::try_from(total?).ok()?);
    SegmentPlan::new(total, segments).ok()
}

/// Date ISO 8601 avec décalage (format de `DateTimeOffset`) en millisecondes Unix.
fn millis(text: &str) -> Option<u64> {
    let timestamp: jiff::Timestamp = text.parse().ok()?;
    u64::try_from(timestamp.as_millisecond()).ok()
}

/// Réglages d'IDM-REA (`settings.json`), convertis ; les réglages des torrents sont ignorés.
fn settings(fields: &serde_json::Map<String, Value>) -> (RawSettings, Vec<String>) {
    let mut raw = RawSettings::default();
    let mut unreadable = Vec::new();
    let mut note = |key: &str, ok: bool| {
        if !ok {
            unreadable.push(key.to_owned());
        }
    };
    for (key, value) in fields {
        match key.as_str() {
            "MaxConcurrentDownloads" => {
                raw.concurrent_downloads = value.as_i64();
                note(key, raw.concurrent_downloads.is_some());
            }
            "ConnectionsPerDownload" => {
                raw.connections_per_download = value.as_i64();
                note(key, raw.connections_per_download.is_some());
            }
            "SpeedLimitBytesPerSecond" => {
                raw.speed_limit_bytes_per_second = value.as_i64();
                note(key, raw.speed_limit_bytes_per_second.is_some());
            }
            "DefaultSaveDirectory" => {
                raw.main_folder = value.as_str().map(str::to_owned);
                note(key, raw.main_folder.is_some());
            }
            "SortByCategory" => raw.sort_by_category = flag(value, key, &mut note),
            "MediaQuality" => {
                raw.media_quality = value.as_str().and_then(MediaQuality::parse);
                note(key, raw.media_quality.is_some());
            }
            "MediaCompatible" => {
                raw.media_compatibility = value.as_bool().map(|compatible| {
                    if compatible {
                        Compatibility::Compatible
                    } else {
                        Compatibility::BestQuality
                    }
                });
                note(key, raw.media_compatibility.is_some());
            }
            "MediaSubtitles" => {
                raw.media_subtitles = value.as_bool().map(|embed| {
                    if embed {
                        Subtitles::EmbedFrEn
                    } else {
                        Subtitles::None
                    }
                });
                note(key, raw.media_subtitles.is_some());
            }
            "PlaylistSubfolder" => raw.playlist_subfolder = flag(value, key, &mut note),
            "CookiesFromBrowser" => {
                raw.cookies = if value.is_null() {
                    Some(Cookies::None)
                } else {
                    value
                        .as_str()
                        .and_then(CookieBrowser::parse)
                        .map(Cookies::From)
                };
                note(key, raw.cookies.is_some());
            }
            "MonitorClipboard" => raw.monitor_clipboard = flag(value, key, &mut note),
            "AutoRetry" => raw.auto_retry = flag(value, key, &mut note),
            "MaxRetries" => {
                raw.max_retries = value.as_i64();
                note(key, raw.max_retries.is_some());
            }
            "StartBeforeConfirmation" => {
                raw.start_before_confirmation = flag(value, key, &mut note);
            }
            "ShowProgressWindow" => raw.show_progress_window = flag(value, key, &mut note),
            "ShowCompletedWindow" => raw.show_completed_window = flag(value, key, &mut note),
            "ShowErrorWindow" => raw.show_failure_window = flag(value, key, &mut note),
            // Torrents (hors v1), agent utilisateur et réglages inconnus : ignorés.
            _ => {}
        }
    }
    (raw, unreadable)
}

fn flag(value: &Value, key: &str, note: &mut impl FnMut(&str, bool)) -> Option<bool> {
    let read = value.as_bool();
    note(key, read.is_some());
    read
}
