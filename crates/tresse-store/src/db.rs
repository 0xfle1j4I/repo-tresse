//! Accès synchrone à la base, utilisé seulement par l'acteur (une connexion, un fil).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, params};
use serde_json::Value;
use tresse_core::{
    ByteCount, ByteRange, Category, Compatibility, CookieBrowser, Cookies, DownloadId,
    DownloadKind, DownloadState, ErrorKind, Failure, FileName, HttpUrl, MediaOptions, MediaQuality,
    RangeSupport, RawSettings, RetryAt, SaveDir, Segment, SegmentPlan, Settings, Sorting,
    Subtitles, Theme,
};

use crate::StoreError;
use crate::records::{Anomaly, Progress, StoredDownload, Validators};
use crate::schema::{configure, migrate};
use crate::text::Stored;

/// Ce que l'ouverture a constaté.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenReport {
    /// Base neuve (première ouverture, ou après une mise de côté).
    pub created: bool,
    /// Base abîmée mise de côté sous ce nom (NEW-17).
    pub set_aside: Option<PathBuf>,
}

/// Téléchargements lus, avec les lignes ignorées ou réparées (NEW-18).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedDownloads {
    /// Téléchargements lisibles, du plus ancien au plus récent.
    pub downloads: Vec<StoredDownload>,
    /// Lignes illisibles, ignorées.
    pub skipped: Vec<Anomaly>,
    /// Lignes gardées après réparation (segments illisibles : reprise depuis le début).
    pub repaired: Vec<Anomaly>,
}

/// Réglages lus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedSettings {
    /// Réglages bruts, à normaliser par le domaine.
    pub raw: RawSettings,
    /// Clés dont la valeur est illisible.
    pub unreadable: Vec<String>,
}

pub(crate) struct Db {
    conn: Connection,
}

enum OpenFailure {
    Corrupt,
    Other(StoreError),
}

impl From<rusqlite::Error> for OpenFailure {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Corrupt,
            _ => Self::Other(StoreError::Sqlite(error)),
        }
    }
}

impl From<StoreError> for OpenFailure {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Sqlite(error) => error.into(),
            other => Self::Other(other),
        }
    }
}

impl Db {
    /// Ouvre (ou crée) la base ; une base abîmée est renommée, jamais supprimée, et une base neuve
    /// prend sa place (NEW-17).
    pub(crate) fn open(path: &Path) -> Result<(Self, OpenReport), StoreError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let existed = path.exists();
        let mut report = OpenReport {
            created: !existed,
            set_aside: None,
        };
        match Self::try_open(path) {
            Ok(db) => Ok((db, report)),
            Err(OpenFailure::Other(error)) => Err(error),
            Err(OpenFailure::Corrupt) => {
                report.set_aside = Some(set_aside(path)?);
                report.created = true;
                match Self::try_open(path) {
                    Ok(db) => Ok((db, report)),
                    Err(OpenFailure::Other(error)) => Err(error),
                    Err(OpenFailure::Corrupt) => Err(StoreError::CannotSetAside {
                        path: path.to_path_buf(),
                    }),
                }
            }
        }
    }

    fn try_open(path: &Path) -> Result<Self, OpenFailure> {
        let mut conn = Connection::open(path)?;
        let check: String = conn.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if check != "ok" {
            return Err(OpenFailure::Corrupt);
        }
        configure(&conn)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// Lit tous les téléchargements ; une ligne illisible est ignorée et signalée.
    pub(crate) fn load_downloads(&self) -> Result<LoadedDownloads, StoreError> {
        let segments = self.load_segments()?;
        let media = self.load_media()?;
        let mut statement = self.conn.prepare(
            "SELECT id, url, page_url, file_name, save_dir, category, kind, state, retry_at,
                    failure_kind, failure_message, failure_detail, total_bytes, downloaded_bytes,
                    ranges, etag, last_modified, attempts, created_at, completed_at, partial_file,
                    sort_root
             FROM downloads ORDER BY created_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Row {
                id: row.get(0)?,
                url: row.get(1)?,
                page_url: row.get(2)?,
                file_name: row.get(3)?,
                save_dir: row.get(4)?,
                category: row.get(5)?,
                kind: row.get(6)?,
                state: row.get(7)?,
                retry_at: row.get(8)?,
                failure_kind: row.get(9)?,
                failure_message: row.get(10)?,
                failure_detail: row.get(11)?,
                total_bytes: row.get(12)?,
                downloaded_bytes: row.get(13)?,
                ranges: row.get(14)?,
                etag: row.get(15)?,
                last_modified: row.get(16)?,
                attempts: row.get(17)?,
                created_at: row.get(18)?,
                completed_at: row.get(19)?,
                partial_file: row.get(20)?,
                sort_root: row.get(21)?,
            })
        })?;
        let mut loaded = LoadedDownloads::default();
        for row in rows {
            let row = row?;
            let anomaly = |reason| Anomaly {
                id: row.id.chars().take(64).collect(),
                reason,
            };
            match row.parse(&media) {
                Err(reason) => loaded.skipped.push(anomaly(reason)),
                Ok(mut download) => {
                    if let Some(total) = row.total_bytes {
                        let parts = segments.get(&row.id).map_or(&[][..], Vec::as_slice);
                        // Taille sans segments : annoncée, sans plan (pas une anomalie).
                        if parts.is_empty() {
                            download.announced_size = u64::try_from(total).ok().map(ByteCount::new);
                            loaded.downloads.push(download);
                            continue;
                        }
                        match plan(total, parts) {
                            Some(plan) => download.plan = Some(plan),
                            None => loaded
                                .repaired
                                .push(anomaly("segments illisibles : reprise depuis le début")),
                        }
                    }
                    loaded.downloads.push(download);
                }
            }
        }
        Ok(loaded)
    }

    fn load_segments(&self) -> Result<HashMap<String, Vec<SegmentRow>>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT download_id, start, end_inclusive, downloaded FROM segments
             ORDER BY download_id, idx",
        )?;
        let mut map: HashMap<String, Vec<SegmentRow>> = HashMap::new();
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?;
        for row in rows {
            let (id, start, end, downloaded) = row?;
            map.entry(id).or_default().push((start, end, downloaded));
        }
        Ok(map)
    }

    fn load_media(&self) -> Result<HashMap<String, MediaRow>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT download_id, quality, compatibility, subtitles, title FROM media_options",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                MediaRow {
                    quality: row.get(1)?,
                    compatibility: row.get(2)?,
                    subtitles: row.get(3)?,
                    title: row.get(4)?,
                },
            ))
        })?;
        rows.collect::<Result<HashMap<_, _>, _>>()
            .map_err(StoreError::from)
    }

    /// Enregistre un téléchargement complet (création ou remplacement), en une transaction.
    pub(crate) fn save_download(&mut self, download: &StoredDownload) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let id = download.id.to_string();
        let (state, retry_at, failure_kind) = state_columns(download.state)?;
        let failure = download.failure.as_ref();
        tx.execute(
            "INSERT INTO downloads (id, url, page_url, file_name, save_dir, category, kind, state,
                 retry_at, failure_kind, failure_message, failure_detail, total_bytes,
                 downloaded_bytes, ranges, etag, last_modified, attempts, created_at, completed_at,
                 partial_file, sort_root)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                 ?18, ?19, ?20, ?21, ?22)
             ON CONFLICT(id) DO UPDATE SET url = excluded.url, page_url = excluded.page_url,
                 file_name = excluded.file_name, save_dir = excluded.save_dir,
                 category = excluded.category, kind = excluded.kind, state = excluded.state,
                 retry_at = excluded.retry_at, failure_kind = excluded.failure_kind,
                 failure_message = excluded.failure_message,
                 failure_detail = excluded.failure_detail, total_bytes = excluded.total_bytes,
                 downloaded_bytes = excluded.downloaded_bytes, ranges = excluded.ranges,
                 etag = excluded.etag, last_modified = excluded.last_modified,
                 attempts = excluded.attempts, created_at = excluded.created_at,
                 completed_at = excluded.completed_at, partial_file = excluded.partial_file,
                 sort_root = excluded.sort_root",
            params![
                id,
                download.url.as_str(),
                download.page_url.as_ref().map(HttpUrl::as_str),
                download.file_name.as_ref().map(FileName::as_str),
                path_text(download.save_dir.as_path())?,
                download.category.name(),
                kind_name(&download.kind),
                state,
                retry_at,
                failure_kind.or(failure.map(|f| f.kind().name())),
                failure.map(Failure::message),
                failure.and_then(Failure::server_detail),
                total_column(download.plan.as_ref(), download.announced_size)?,
                db_int(download.downloaded_without_plan.get())?,
                i64::from(download.ranges == RangeSupport::Supported),
                bounded(download.validators.etag.as_deref()),
                bounded(download.validators.last_modified.as_deref()),
                i64::from(download.attempts),
                db_int(download.created_at)?,
                download.completed_at.map(db_int).transpose()?,
                download
                    .partial_file
                    .as_deref()
                    .map(path_text)
                    .transpose()?,
                download
                    .sort_root
                    .as_ref()
                    .map(|root| path_text(root.as_path()))
                    .transpose()?,
            ],
        )?;
        let segments = download
            .plan
            .as_ref()
            .map_or(&[][..], SegmentPlan::segments);
        write_segments(&tx, &id, segments)?;
        tx.execute("DELETE FROM media_options WHERE download_id = ?1", [&id])?;
        if let DownloadKind::Media(options) = &download.kind {
            tx.execute(
                "INSERT INTO media_options (download_id, quality, compatibility, subtitles, title)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    options.quality.name(),
                    options.compatibility.name(),
                    options.subtitles.name(),
                    options.title.as_ref().map(FileName::as_str),
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Enregistre un lot de progressions en une transaction ; un téléchargement retiré entre-temps
    /// est ignoré.
    pub(crate) fn save_progress(&mut self, batch: &[Progress]) -> Result<(), StoreError> {
        if batch.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        for progress in batch {
            let id = progress.id.to_string();
            let (state, retry_at, failure_kind) = state_columns(progress.state)?;
            let total = total_column(progress.plan.as_ref(), progress.announced_size)?;
            let updated = tx.execute(
                "UPDATE downloads SET state = ?2, retry_at = ?3,
                     failure_kind = COALESCE(?4, failure_kind), downloaded_bytes = ?5,
                     attempts = ?6, total_bytes = ?7
                 WHERE id = ?1",
                params![
                    id,
                    state,
                    retry_at,
                    failure_kind,
                    db_int(progress.downloaded_without_plan.get())?,
                    i64::from(progress.attempts),
                    total,
                ],
            )?;
            if updated == 1 {
                // Sans plan, plus de segments : la base reste fidèle à la mémoire.
                let segments = progress
                    .plan
                    .as_ref()
                    .map_or(&[][..], SegmentPlan::segments);
                write_segments(&tx, &id, segments)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Retire un téléchargement (ses segments et options suivent).
    pub(crate) fn remove(&mut self, id: DownloadId) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM downloads WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }

    /// Enregistre les réglages (une ligne par champ, valeur en JSON), en une transaction.
    pub(crate) fn save_settings(&mut self, settings: &Settings) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM settings", [])?;
        for (key, value) in settings_values(settings) {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                params![key, value.to_string()],
            )?;
        }
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('settingsVersion', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [Settings::SCHEMA_VERSION.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Lit les réglages ; une valeur illisible est signalée, une clé inconnue ignorée.
    pub(crate) fn load_settings(&self) -> Result<LoadedSettings, StoreError> {
        let mut statement = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut loaded = LoadedSettings::default();
        for row in rows {
            let (key, text) = row?;
            let value = serde_json::from_str::<Value>(&text).ok();
            if !value.is_some_and(|value| apply_setting(&mut loaded.raw, &key, &value)) {
                loaded.unreadable.push(key.chars().take(64).collect());
            }
        }
        Ok(loaded)
    }

    /// Valeur d'une clé de `meta`.
    pub(crate) fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Écrit une clé de `meta`.
    pub(crate) fn set_meta(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}

/// Ligne brute de `downloads`.
struct Row {
    id: String,
    url: String,
    page_url: Option<String>,
    file_name: Option<String>,
    save_dir: String,
    category: String,
    kind: String,
    state: String,
    retry_at: Option<i64>,
    failure_kind: Option<String>,
    failure_message: Option<String>,
    failure_detail: Option<String>,
    total_bytes: Option<i64>,
    downloaded_bytes: i64,
    ranges: i64,
    etag: Option<String>,
    last_modified: Option<String>,
    attempts: i64,
    created_at: i64,
    completed_at: Option<i64>,
    partial_file: Option<String>,
    sort_root: Option<String>,
}

/// Ligne brute de `segments` : début, fin (comprise), octets écrits.
type SegmentRow = (i64, i64, i64);

/// Ligne brute de `media_options`.
struct MediaRow {
    quality: String,
    compatibility: String,
    subtitles: String,
    title: Option<String>,
}

impl Row {
    /// Téléchargement de la ligne, sans son plan ; la raison du refus sinon.
    fn parse(&self, media: &HashMap<String, MediaRow>) -> Result<StoredDownload, &'static str> {
        let id = DownloadId::parse(&self.id).map_err(|_| "identifiant illisible")?;
        let url = HttpUrl::parse(&self.url).map_err(|_| "adresse illisible")?;
        let page_url = match &self.page_url {
            Some(page) => Some(HttpUrl::parse(page).map_err(|_| "adresse de page illisible")?),
            None => None,
        };
        let file_name = match &self.file_name {
            Some(name) => Some(FileName::new(name).map_err(|_| "nom de fichier illisible")?),
            None => None,
        };
        let save_dir = SaveDir::new(&self.save_dir).map_err(|_| "dossier illisible")?;
        let category = Category::parse(&self.category).ok_or("catégorie inconnue")?;
        let kind = match self.kind.as_str() {
            "file" => DownloadKind::File,
            "media" => DownloadKind::Media(
                media
                    .get(&self.id)
                    .and_then(MediaRow::parse)
                    .ok_or("options vidéo illisibles")?,
            ),
            _ => return Err("nature inconnue"),
        };
        let state = parse_state(&self.state, self.retry_at, self.failure_kind.as_deref())
            .ok_or("état illisible")?;
        let failure = self.failure()?;
        let ranges = match self.ranges {
            0 => RangeSupport::Unsupported,
            1 => RangeSupport::Supported,
            _ => return Err("plages illisibles"),
        };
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
            plan: None,
            downloaded_without_plan: ByteCount::new(
                u64::try_from(self.downloaded_bytes).map_err(|_| "progression illisible")?,
            ),
            announced_size: None,
            ranges,
            validators: Validators {
                etag: self.etag.clone().filter(|v| v.len() <= Validators::MAX_LEN),
                last_modified: self
                    .last_modified
                    .clone()
                    .filter(|v| v.len() <= Validators::MAX_LEN),
            },
            attempts: u32::try_from(self.attempts).map_err(|_| "tentatives illisibles")?,
            created_at: u64::try_from(self.created_at).map_err(|_| "date illisible")?,
            completed_at: self
                .completed_at
                .map(u64::try_from)
                .transpose()
                .map_err(|_| "date illisible")?,
            partial_file: self.partial_file.as_ref().map(PathBuf::from),
            sort_root: match &self.sort_root {
                Some(root) => {
                    Some(SaveDir::new(root).map_err(|_| "dossier de rangement illisible")?)
                }
                None => None,
            },
        })
    }

    fn failure(&self) -> Result<Option<Failure>, &'static str> {
        let (Some(kind), Some(message)) = (&self.failure_kind, &self.failure_message) else {
            return Ok(None);
        };
        let kind = ErrorKind::parse(kind).ok_or("nature d'échec inconnue")?;
        // Un message abîmé ne fait pas perdre le téléchargement : l'échec est seulement oublié.
        Ok(Failure::new(kind, message)
            .ok()
            .map(|failure| match &self.failure_detail {
                Some(detail) => failure.with_server_detail(detail),
                None => failure,
            }))
    }
}

impl MediaRow {
    fn parse(&self) -> Option<MediaOptions> {
        Some(MediaOptions {
            quality: MediaQuality::parse(&self.quality)?,
            compatibility: Compatibility::parse(&self.compatibility)?,
            subtitles: Subtitles::parse(&self.subtitles)?,
            title: match &self.title {
                Some(title) => Some(FileName::new(title).ok()?),
                None => None,
            },
        })
    }
}

/// Colonne `total_bytes` : la taille du plan, sinon la taille annoncée (relue sans segments).
fn total_column(
    plan: Option<&SegmentPlan>,
    announced: Option<ByteCount>,
) -> Result<Option<i64>, StoreError> {
    plan.map(SegmentPlan::total)
        .or(announced)
        .map(|total| db_int(total.get()))
        .transpose()
}

/// Plan relu ; `None` s'il n'est pas une partition exacte (la reprise repartira du début).
fn plan(total: i64, parts: &[SegmentRow]) -> Option<SegmentPlan> {
    let total = ByteCount::new(u64::try_from(total).ok()?);
    let segments = parts
        .iter()
        .map(|&(start, end, downloaded)| {
            let range =
                ByteRange::new(u64::try_from(start).ok()?, u64::try_from(end).ok()?).ok()?;
            Segment::with_downloaded(range, ByteCount::new(u64::try_from(downloaded).ok()?)).ok()
        })
        .collect::<Option<Vec<_>>>()?;
    SegmentPlan::new(total, segments).ok()
}

fn write_segments(tx: &Transaction<'_>, id: &str, segments: &[Segment]) -> Result<(), StoreError> {
    tx.execute("DELETE FROM segments WHERE download_id = ?1", [id])?;
    let mut insert = tx.prepare_cached(
        "INSERT INTO segments (download_id, idx, start, end_inclusive, downloaded)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (index, segment) in segments.iter().enumerate() {
        insert.execute(params![
            id,
            i64::try_from(index).map_err(|_| StoreError::ValueTooLarge)?,
            db_int(segment.range().start())?,
            db_int(segment.range().end_inclusive())?,
            db_int(segment.downloaded().get())?,
        ])?;
    }
    Ok(())
}

/// Colonnes `state`, `retry_at`, `failure_kind` d'un état.
fn state_columns(
    state: DownloadState,
) -> Result<(&'static str, Option<i64>, Option<&'static str>), StoreError> {
    Ok(match state {
        DownloadState::PendingConfirmation => ("pendingConfirmation", None, None),
        DownloadState::Queued => ("queued", None, None),
        DownloadState::Connecting => ("connecting", None, None),
        DownloadState::Downloading => ("downloading", None, None),
        DownloadState::Retrying(at) => ("retrying", Some(db_int(at.unix_millis())?), None),
        DownloadState::Paused => ("paused", None, None),
        DownloadState::Failed(kind) => ("failed", None, Some(kind.name())),
        DownloadState::Completed => ("completed", None, None),
        DownloadState::Removed => ("removed", None, None),
    })
}

fn parse_state(name: &str, retry_at: Option<i64>, failure: Option<&str>) -> Option<DownloadState> {
    Some(match name {
        "pendingConfirmation" => DownloadState::PendingConfirmation,
        "queued" => DownloadState::Queued,
        "connecting" => DownloadState::Connecting,
        "downloading" => DownloadState::Downloading,
        "retrying" => {
            DownloadState::Retrying(RetryAt::from_unix_millis(u64::try_from(retry_at?).ok()?))
        }
        "paused" => DownloadState::Paused,
        "failed" => DownloadState::Failed(ErrorKind::parse(failure?)?),
        "completed" => DownloadState::Completed,
        _ => return None,
    })
}

fn kind_name(kind: &DownloadKind) -> &'static str {
    match kind {
        DownloadKind::Media(_) => "media",
        _ => "file",
    }
}

/// Entier enregistrable (`SQLite` : i64).
fn db_int(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::ValueTooLarge)
}

/// Texte borné (validateurs HTTP) ; une valeur trop longue n'est pas gardée.
fn bounded(value: Option<&str>) -> Option<&str> {
    value.filter(|text| text.len() <= Validators::MAX_LEN)
}

fn path_text(path: &Path) -> Result<&str, StoreError> {
    path.to_str().ok_or(StoreError::NonUtf8Path)
}

/// Renomme la base abîmée (et ses fichiers WAL) en `<nom>.abimee-<millisecondes>`.
fn set_aside(path: &Path) -> Result<PathBuf, StoreError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".abimee-{millis}"));
    let aside = PathBuf::from(name);
    if aside.exists() {
        return Err(StoreError::CannotSetAside {
            path: path.to_path_buf(),
        });
    }
    fs::rename(path, &aside).map_err(|_| StoreError::CannotSetAside {
        path: path.to_path_buf(),
    })?;
    for suffix in ["-wal", "-shm"] {
        let mut companion = path.as_os_str().to_owned();
        companion.push(suffix);
        let companion = PathBuf::from(companion);
        if companion.exists() {
            let mut target = aside.as_os_str().to_owned();
            target.push(suffix);
            fs::rename(&companion, PathBuf::from(target))?;
        }
    }
    Ok(aside)
}

/// Réglages enregistrés, une valeur JSON par champ (noms du contrat).
fn settings_values(settings: &Settings) -> Vec<(&'static str, Value)> {
    let mut values = vec![
        (
            "maxConcurrentDownloads",
            Value::from(settings.concurrent_downloads.get()),
        ),
        (
            "connectionsPerDownload",
            Value::from(settings.connections_per_download.get()),
        ),
        (
            "speedLimitBytesPerSecond",
            Value::from(
                settings
                    .speed_limit
                    .bytes_per_second()
                    .map_or(0, std::num::NonZeroU64::get),
            ),
        ),
        (
            "sortByCategory",
            Value::from(settings.sorting == Sorting::ByCategory),
        ),
        ("mediaQuality", Value::from(settings.media_quality.name())),
        (
            "mediaCompatibility",
            Value::from(settings.media_compatibility.name()),
        ),
        (
            "mediaSubtitles",
            Value::from(settings.media_subtitles.name()),
        ),
        (
            "playlistSubfolder",
            Value::from(settings.playlist_subfolder),
        ),
        (
            "cookiesFromBrowser",
            settings
                .cookies_from_browser
                .map_or(Value::Null, |browser| Value::from(browser.name())),
        ),
        ("monitorClipboard", Value::from(settings.monitor_clipboard)),
        ("startWithSystem", Value::from(settings.start_with_system)),
        ("recordOriginUrl", Value::from(settings.record_origin_url)),
        ("checkUpdates", Value::from(settings.check_updates)),
        ("testVersions", Value::from(settings.test_versions)),
        ("autoRetry", Value::from(settings.auto_retry)),
        (
            "maxRetries",
            Value::from(settings.retry.max_attempts_without_progress()),
        ),
        (
            "startBeforeConfirmation",
            Value::from(settings.start_before_confirmation),
        ),
        (
            "showProgressWindow",
            Value::from(settings.show_progress_window),
        ),
        (
            "showCompletedWindow",
            Value::from(settings.show_completed_window),
        ),
        (
            "showFailureWindow",
            Value::from(settings.show_failure_window),
        ),
        ("theme", Value::from(settings.theme.name())),
    ];
    // Un dossier dont le chemin n'est pas en UTF-8 n'est pas enregistré : défaut au prochain démarrage.
    if let Some(folder) = settings.main_folder.as_path().to_str() {
        values.push(("defaultSaveDirectory", Value::from(folder)));
    }
    values
}

/// Range une valeur lue dans les réglages bruts ; faux si elle est illisible. Les clés inconnues
/// (version plus récente) sont acceptées et ignorées.
fn apply_setting(raw: &mut RawSettings, key: &str, value: &Value) -> bool {
    let int = || value.as_i64();
    let flag = || value.as_bool();
    let text = || value.as_str();
    match key {
        "maxConcurrentDownloads" => set(&mut raw.concurrent_downloads, int()),
        "connectionsPerDownload" => set(&mut raw.connections_per_download, int()),
        "speedLimitBytesPerSecond" => set(&mut raw.speed_limit_bytes_per_second, int()),
        "defaultSaveDirectory" => set(&mut raw.main_folder, text().map(str::to_owned)),
        "sortByCategory" => set(&mut raw.sort_by_category, flag()),
        "mediaQuality" => set(&mut raw.media_quality, text().and_then(MediaQuality::parse)),
        "mediaCompatibility" => set(
            &mut raw.media_compatibility,
            text().and_then(Compatibility::parse),
        ),
        "mediaSubtitles" => set(&mut raw.media_subtitles, text().and_then(Subtitles::parse)),
        "playlistSubfolder" => set(&mut raw.playlist_subfolder, flag()),
        "cookiesFromBrowser" => set(
            &mut raw.cookies,
            if value.is_null() {
                Some(Cookies::None)
            } else {
                text().and_then(CookieBrowser::parse).map(Cookies::From)
            },
        ),
        "monitorClipboard" => set(&mut raw.monitor_clipboard, flag()),
        "startWithSystem" => set(&mut raw.start_with_system, flag()),
        "recordOriginUrl" => set(&mut raw.record_origin_url, flag()),
        "checkUpdates" => set(&mut raw.check_updates, flag()),
        "testVersions" => set(&mut raw.test_versions, flag()),
        "autoRetry" => set(&mut raw.auto_retry, flag()),
        "maxRetries" => set(&mut raw.max_retries, int()),
        "startBeforeConfirmation" => set(&mut raw.start_before_confirmation, flag()),
        "showProgressWindow" => set(&mut raw.show_progress_window, flag()),
        "showCompletedWindow" => set(&mut raw.show_completed_window, flag()),
        "showFailureWindow" => set(&mut raw.show_failure_window, flag()),
        "theme" => set(&mut raw.theme, text().and_then(Theme::parse)),
        _ => true,
    }
}

fn set<T>(slot: &mut Option<T>, value: Option<T>) -> bool {
    let readable = value.is_some();
    *slot = value;
    readable
}
