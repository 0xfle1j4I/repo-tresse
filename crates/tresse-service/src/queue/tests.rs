//! Tests de la file en temps simulé, avec un faux exécuteur scripté qui crée de vrais fichiers
//! partiels et finaux, comme le moteur (catalogue : SVC-01 à SVC-03, REL-04 à REL-11, NEW-23).

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tresse_api::{
    AddRequest, BackendEvent, Category, ConfirmRequest, DownloadSnapshot, DownloadStatus,
    FailureKind, FindByAddressRequest, IdRequest, LinkKind, MoveRequest, ScheduleRequest,
    StartMode, UpdateSettingsRequest,
};
use tresse_core::{
    ByteCount, ConnectionCount, ErrorKind, FileName, HttpUrl, RangeSupport, SegmentPlan, SpeedLimit,
};
use tresse_engine::{
    EngineError, Finished, Job, OriginNote, RemoteFile, Update, partial_path, reserve_name,
};
use tresse_media::arguments::{Scope, final_name, work_stem};
use tresse_media::info::Analysis;
use tresse_media::install::InstallProgress;
use tresse_media::tools::Tool;
use tresse_media::ytdlp::MediaFailure;

use super::media::{AnalyzeJob, InstallFailure, MediaJob, MediaUpdate, ToolsReport, report};
use super::runner::Runner;
use super::{Config, start_with};
use crate::{CaptureRequest, ServiceHandle};

pub(super) const MIB: u64 = 1024 * 1024;

/// Issue d'une tentative.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// Reçoit `size` octets en `seconds` secondes, puis termine.
    Complete { size: u64, seconds: u64 },
    /// Échoue tout de suite avec ce statut HTTP.
    Http(u16),
    /// Reçoit jusqu'à `bytes`, puis plus rien (erreur passagère).
    Cut { size: u64, bytes: u64 },
    /// Avance presque jusqu'au bout, puis attend qu'on l'arrête.
    Hang { size: u64 },
    /// Annonce sa taille, puis attend qu'on l'arrête sans rien recevoir.
    Stuck { size: u64 },
}

/// Issue d'une tentative de téléchargement vidéo.
#[derive(Debug, Clone, Copy)]
pub(super) enum MediaStep {
    /// Reçoit `size` octets en `seconds` secondes, puis termine.
    Complete { size: u64, seconds: u64 },
    /// Échoue tout de suite avec cette nature.
    Fail(ErrorKind),
    /// Commence, puis attend qu'on l'arrête.
    Hang,
}

#[derive(Debug, Default)]
pub(super) struct Book {
    scripts: HashMap<String, VecDeque<Step>>,
    /// Outils vidéo installés.
    pub tools_ready: bool,
    /// Installations lancées.
    pub installs: usize,
    /// Échecs des prochaines installations, dans l'ordre.
    pub install_failures: VecDeque<InstallFailure>,
    /// Retient l'installation jusqu'à ce que le test la libère (état intermédiaire stable).
    pub install_gate: Option<Arc<tokio::sync::Notify>>,
    /// Analyses lancées.
    pub analyses: usize,
    /// Délai de chaque analyse lancée, dans l'ordre.
    pub analysis_timeouts: Vec<Duration>,
    media_scripts: HashMap<String, VecDeque<MediaStep>>,
    /// Vidéos lancées (chemin de l'adresse).
    pub media_starts: Vec<String>,
    active: usize,
    max_active: usize,
    /// (chemin de l'adresse, octets déjà là au départ).
    starts: Vec<(String, u64)>,
    /// (chemin de l'adresse, note d'origine demandée), transferts et vidéos.
    origins: Vec<(String, OriginNote)>,
    cancelled: usize,
    limit: Option<SpeedLimit>,
    /// Réponse de la liste des versions publiées (NEW-29) : corps, ou statut d'échec.
    pub feed: Option<Result<String, u16>>,
    /// Interrogations de cette liste.
    pub feed_requests: usize,
}

/// Faux exécuteur : chaque chemin d'adresse suit son scénario, une étape par tentative.
#[derive(Debug, Clone, Default)]
pub(super) struct Fake(Arc<Mutex<Book>>);

impl Fake {
    pub(super) fn book<T>(&self, read: impl FnOnce(&mut Book) -> T) -> T {
        read(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn script(&self, path: &str, steps: &[Step]) {
        self.book(|book| {
            book.scripts
                .insert(path.to_owned(), steps.iter().copied().collect());
        });
    }

    fn starts(&self) -> Vec<(String, u64)> {
        self.book(|book| book.starts.clone())
    }

    pub(super) fn origins(&self) -> Vec<(String, OriginNote)> {
        self.book(|book| book.origins.clone())
    }

    pub(super) fn script_media(&self, path: &str, steps: &[MediaStep]) {
        self.book(|book| {
            book.media_scripts
                .insert(path.to_owned(), steps.iter().copied().collect());
        });
    }

    /// Faux yt-dlp : fichiers de travail au nom technique, fichier final au titre.
    async fn media(
        self,
        job: MediaJob,
        updates: UnboundedSender<MediaUpdate>,
        cancel: CancellationToken,
    ) -> Result<Finished, MediaFailure> {
        let path = job.url.as_url().path().to_owned();
        let step = self.book(|book| {
            book.media_starts.push(path.clone());
            book.origins.push((path.clone(), job.origin));
            book.media_scripts
                .get_mut(&path)
                .and_then(VecDeque::pop_front)
                .unwrap_or(MediaStep::Complete {
                    size: MIB,
                    seconds: 1,
                })
        });
        let dir = job.save_dir.as_path();
        let disk = |_| MediaFailure {
            kind: ErrorKind::Disk,
            message: "Disque.".to_owned(),
            detail: None,
        };
        std::fs::create_dir_all(dir).map_err(disk)?;
        let part = dir.join(format!("{}.f137.mp4.part", work_stem(job.id)));
        std::fs::write(&part, b"morceau").map_err(disk)?;
        let update = |downloaded: u64, total: u64, phase: Option<&str>| MediaUpdate {
            downloaded,
            total: Some(total),
            phase: phase.map(str::to_owned),
            started: true,
            title: Some("Titre de yt-dlp".to_owned()),
        };
        let (size, seconds) = match step {
            MediaStep::Fail(kind) => {
                return Err(MediaFailure {
                    kind,
                    message: "Coupure simulée.".to_owned(),
                    detail: Some("ERROR: Connection reset by peer".to_owned()),
                });
            }
            MediaStep::Hang => {
                let _ = updates.send(update(3 * MIB, 8 * MIB, None));
                cancel.cancelled().await;
                return Err(MediaFailure::cancelled());
            }
            MediaStep::Complete { size, seconds } => (size, seconds),
        };
        let ticks = (seconds * 4).max(1);
        for tick in 1..=ticks {
            tokio::select! {
                () = cancel.cancelled() => return Err(MediaFailure::cancelled()),
                () = tokio::time::sleep(Duration::from_millis(250)) => {}
            }
            let phase = (tick == ticks).then_some("Fusion de la vidéo et de l'audio...");
            // Comme yt-dlp : la taille annoncée est une estimation, le fichier fini diffère.
            let _ = updates.send(update(size / ticks * tick, size + size / 16, phase));
        }
        let title = job.options.title.as_ref().map_or_else(
            || "Titre de yt-dlp".to_owned(),
            |title| title.as_str().to_owned(),
        );
        let (path, file_name) =
            reserve_name(dir, &final_name(&title, "mp4")).map_err(|_| MediaFailure {
                kind: ErrorKind::Disk,
                message: "Nom.".to_owned(),
                detail: None,
            })?;
        std::fs::write(&path, vec![0_u8; usize::try_from(size).unwrap()]).map_err(disk)?;
        let _ = std::fs::remove_file(&part);
        Ok(Finished {
            path,
            file_name,
            size: ByteCount::new(size),
        })
    }

    async fn transfer(
        self,
        job: Job,
        updates: UnboundedSender<Update>,
        cancel: CancellationToken,
    ) -> Result<Finished, EngineError> {
        let path = job.request.url.as_url().path().to_owned();
        let resumed = job
            .resume
            .as_ref()
            .filter(|resume| resume.partial_file.is_file())
            .and_then(|resume| resume.plan.as_ref())
            .map_or(0, |plan| plan.downloaded().get());
        let step = self.book(|book| {
            book.active += 1;
            book.max_active = book.max_active.max(book.active);
            book.starts.push((path.clone(), resumed));
            book.origins.push((path.clone(), job.origin));
            book.scripts
                .get_mut(&path)
                .and_then(VecDeque::pop_front)
                .unwrap_or(Step::Complete {
                    size: MIB,
                    seconds: 1,
                })
        });
        let result = play(&job, step, &updates, &cancel).await;
        self.book(|book| {
            book.active -= 1;
            if matches!(result, Err(EngineError::Cancelled)) {
                book.cancelled += 1;
            }
        });
        result
    }
}

impl Runner for Fake {
    fn run(
        &self,
        job: Job,
        updates: UnboundedSender<Update>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, EngineError>> + Send + 'static {
        self.clone().transfer(job, updates, cancel)
    }

    fn set_limit(&self, limit: SpeedLimit) {
        self.book(|book| book.limit = Some(limit));
    }

    fn fetch_document(
        &self,
        _url: HttpUrl,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<u8>, EngineError>> + Send + 'static {
        let answer = self.book(|book| {
            book.feed_requests += 1;
            book.feed.clone()
        });
        async move {
            match answer {
                Some(Ok(body)) if body.len() <= limit => Ok(body.into_bytes()),
                Some(Ok(_)) => Err(EngineError::TooLarge),
                Some(Err(status)) => Err(EngineError::Http { status }),
                None => Err(EngineError::Http { status: 503 }),
            }
        }
    }

    fn tools(&self) -> Option<ToolsReport> {
        Some(report(self.book(|book| book.tools_ready)))
    }

    fn install_tools(
        &self,
        progress: UnboundedSender<InstallProgress>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), InstallFailure>> + Send + 'static {
        let fake = self.clone();
        async move {
            fake.book(|book| book.installs += 1);
            for (rank, tool) in [Tool::YtDlp, Tool::Deno].into_iter().enumerate() {
                tokio::select! {
                    () = cancel.cancelled() => {
                        return Err(InstallFailure {
                            kind: ErrorKind::Cancelled,
                            message: "Arrêt.".to_owned(),
                        });
                    }
                    () = tokio::time::sleep(Duration::from_millis(500)) => {}
                }
                let _ = progress.send(InstallProgress {
                    tool,
                    index: rank + 1,
                    count: 2,
                    downloaded: 100,
                    total: 100,
                });
            }
            if let Some(gate) = fake.book(|book| book.install_gate.clone()) {
                gate.notified().await;
            }
            if let Some(failure) = fake.book(|book| book.install_failures.pop_front()) {
                return Err(failure);
            }
            fake.book(|book| book.tools_ready = true);
            Ok(())
        }
    }

    fn analyze(
        &self,
        job: AnalyzeJob,
        _cancel: CancellationToken,
    ) -> impl Future<Output = Result<Analysis, MediaFailure>> + Send + 'static {
        let fake = self.clone();
        async move {
            fake.book(|book| {
                book.analyses += 1;
                book.analysis_timeouts.push(job.timeout);
            });
            tokio::time::sleep(Duration::from_secs(1)).await;
            if job.url.as_url().path().contains("indisponible") {
                return Err(MediaFailure::from_tool(Some(
                    "ERROR: [youtube] abc: Video unavailable",
                )));
            }
            let json = match job.scope {
                Scope::Single => VIDEO_JSON,
                Scope::Playlist => PLAYLIST_JSON,
            };
            Ok(Analysis::parse(json, &job.url).unwrap())
        }
    }

    fn run_media(
        &self,
        job: MediaJob,
        updates: UnboundedSender<MediaUpdate>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, MediaFailure>> + Send + 'static {
        self.clone().media(job, updates, cancel)
    }
}

/// Réponse de `yt-dlp -J` pour une vidéo.
const VIDEO_JSON: &str = r#"{"_type": "video", "title": "Mon clip", "duration": 61.4,
    "webpage_url": "https://www.youtube.com/watch?v=abc", "formats": [
    {"format_id": "137", "ext": "mp4", "height": 1080, "vcodec": "avc1.640028", "acodec": "none", "filesize": 2000},
    {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 1000}]}"#;
/// Réponse de `yt-dlp -J --flat-playlist` pour une playlist.
const PLAYLIST_JSON: &str = r#"{"_type": "playlist", "title": "Ma playlist", "entries": [
    {"url": "https://www.youtube.com/watch?v=un", "title": "Un", "duration": 10},
    {"url": "https://www.youtube.com/watch?v=deux", "title": "Deux"}]}"#;

async fn play(
    job: &Job,
    step: Step,
    updates: &UnboundedSender<Update>,
    cancel: &CancellationToken,
) -> Result<Finished, EngineError> {
    let (size, stop_at, ticks) = match step {
        Step::Http(status) => return Err(EngineError::Http { status }),
        Step::Complete { size, seconds } => (size, size, (seconds * 4).max(1)),
        Step::Cut { size, bytes } => (size, bytes, 8),
        Step::Hang { size } => (size, size - 1, 40),
        Step::Stuck { size } => (size, 0, 1),
    };
    let name = job.file_name.clone().unwrap_or_else(|| {
        let url = job.request.url.as_url();
        FileName::sanitize(url.path_segments().and_then(Iterator::last).unwrap_or(""))
    });
    let resume = job
        .resume
        .clone()
        .filter(|resume| resume.partial_file.is_file());
    let partial = resume.as_ref().map_or_else(
        || partial_path(job.save_dir.as_path(), &name, job.id),
        |resume| resume.partial_file.clone(),
    );
    let mut plan = resume.and_then(|resume| resume.plan).unwrap_or_else(|| {
        SegmentPlan::initial(
            ByteCount::new(size),
            ConnectionCount::new(1).unwrap(),
            RangeSupport::Supported,
        )
        .unwrap()
    });
    std::fs::create_dir_all(job.save_dir.as_path()).map_err(EngineError::Disk)?;
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&partial)
        .and_then(|file| file.set_len(size))
        .map_err(EngineError::Disk)?;
    let _ = updates.send(Update::Started {
        remote: RemoteFile {
            url: job.request.url.clone(),
            size: Some(ByteCount::new(size)),
            ranges: RangeSupport::Supported,
            validator: Some("\"v1\"".to_owned()),
            file_name: Some(name.clone()),
            name_from_server: false,
            html: false,
        },
        file_name: name.clone(),
        partial_file: partial.clone(),
    });
    let chunk = (size / ticks).max(1);
    while plan.downloaded().get() < stop_at {
        tokio::select! {
            () = cancel.cancelled() => return Err(EngineError::Cancelled),
            () = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
        let left = stop_at - plan.downloaded().get();
        plan.record(0, ByteCount::new(chunk.min(left))).unwrap();
        let _ = updates.send(Update::Live {
            received: plan.downloaded(),
        });
        let _ = updates.send(Update::Progress {
            plan: Some(plan.clone()),
            received: ByteCount::ZERO,
        });
    }
    match step {
        Step::Cut { .. } => Err(EngineError::Stalled),
        Step::Hang { .. } | Step::Stuck { .. } => {
            cancel.cancelled().await;
            Err(EngineError::Cancelled)
        }
        _ => {
            let (path, file_name) = reserve_name(job.save_dir.as_path(), &name)?;
            std::fs::rename(&partial, &path).map_err(EngineError::Disk)?;
            Ok(Finished {
                path,
                file_name,
                size: ByteCount::new(size),
            })
        }
    }
}

pub(super) fn config(dir: &Path) -> Config {
    Config {
        database: dir.join("tresse.db"),
        user_downloads: dir.join("Telechargements"),
        tools: None,
        idm_rea: None,
        temp: None,
    }
}

pub(super) fn launch(dir: &Path, fake: &Fake) -> (ServiceHandle, JoinHandle<()>) {
    let (service, actor, _report) = start_with(&config(dir), fake.clone()).unwrap();
    (service, tokio::spawn(actor))
}

async fn add(service: &ServiceHandle, path: &str, start_mode: StartMode) -> DownloadSnapshot {
    service
        .add(AddRequest {
            url: format!("https://exemple.org{path}"),
            save_dir: None,
            file_name: None,
            start_mode,
        })
        .await
        .unwrap()
}

async fn capture(service: &ServiceHandle, path: &str) -> DownloadSnapshot {
    service
        .capture(CaptureRequest {
            url: format!("https://exemple.org{path}"),
            page_url: Some("https://exemple.org/page".to_owned()),
            page_title: Some("Page\u{7} d'exemple".to_owned()),
            file_name: None,
            cookie: Some("session=secrete".to_owned()),
            user_agent: Some("Navigateur/1.0".to_owned()),
        })
        .await
        .unwrap()
}

pub(super) async fn get(service: &ServiceHandle, id: &tresse_api::DownloadId) -> DownloadSnapshot {
    service.get(IdRequest { id: id.clone() }).await.unwrap()
}

/// Attend (en temps simulé) que le téléchargement remplisse la condition.
pub(super) async fn until(
    service: &ServiceHandle,
    id: &tresse_api::DownloadId,
    wanted: impl Fn(&DownloadSnapshot) -> bool,
) -> DownloadSnapshot {
    for _ in 0..20_000 {
        let snapshot = get(service, id).await;
        if wanted(&snapshot) {
            return snapshot;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("état attendu jamais atteint : {:?}", get(service, id).await);
}

pub(super) async fn status(
    service: &ServiceHandle,
    id: &tresse_api::DownloadId,
    wanted: DownloadStatus,
) -> DownloadSnapshot {
    until(service, id, |s| s.status == wanted).await
}

/// Fichiers sous `dir` dont le nom finit par `suffix`.
pub(super) fn files_ending(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.to_string_lossy().ends_with(suffix) {
                found.push(path);
            }
        }
    }
    found
}

pub(super) async fn wait_files(dir: &Path, suffix: &str, count: usize) {
    for _ in 0..20_000 {
        if files_ending(dir, suffix).len() == count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{suffix} : {:?}", files_ending(dir, suffix));
}

#[tokio::test(start_paused = true)]
async fn svc_01_queue_respects_concurrency_limit_and_state_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut ids = Vec::new();
    for n in 0..5 {
        let path = format!("/f{n}.zip");
        // Les trois premiers occupent leur place jusqu'à leur pause.
        let step = if n < 3 {
            Step::Hang { size: 64 * MIB }
        } else {
            Step::Complete {
                size: 4 * MIB,
                seconds: 2,
            }
        };
        fake.script(&path, &[step]);
        ids.push(add(&service, &path, StartMode::Now).await.id);
    }
    for id in &ids[..3] {
        until(&service, id, |s| s.downloaded_bytes >= 4 * MIB).await;
    }
    // Trois places par défaut : les deux derniers attendent, dans l'ordre d'ajout.
    for id in &ids[3..] {
        assert_eq!(get(&service, id).await.status, DownloadStatus::Queued);
    }
    // Une place libérée par la pause : le suivant part, puis celui d'après à la fin du premier.
    service
        .pause(IdRequest { id: ids[0].clone() })
        .await
        .unwrap();
    status(&service, &ids[3], DownloadStatus::Completed).await;
    status(&service, &ids[4], DownloadStatus::Completed).await;
    assert_eq!(fake.book(|book| book.max_active), 3);
    let order: Vec<String> = fake.starts().into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        order,
        ["/f0.zip", "/f1.zip", "/f2.zip", "/f3.zip", "/f4.zip"]
    );
    // Arrêt pendant un transfert : au redémarrage, tout est là, rien ne repart tout seul et la
    // progression synchronisée est gardée.
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    let (service, actor) = launch(dir.path(), &fake);
    let page = service
        .list(tresse_api::ListRequest {
            filter: None,
            offset: None,
            limit: None,
        })
        .await
        .unwrap();
    assert_eq!(page.total, 5);
    for id in &ids[..3] {
        let again = get(&service, id).await;
        assert_eq!(again.status, DownloadStatus::Paused);
        assert!(again.downloaded_bytes >= 4 * MIB, "{again:?}");
        assert_eq!(again.total_bytes, Some(64 * MIB));
    }
    for id in &ids[3..] {
        assert_eq!(get(&service, id).await.status, DownloadStatus::Completed);
    }
    assert_eq!(files_ending(dir.path(), ".zip").len(), 2);
    assert_eq!(fake.starts().len(), 5);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn svc_02_pause_keeps_progress_and_start_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script(
        "/a.zip",
        &[
            Step::Hang { size: 8 * MIB },
            Step::Complete {
                size: 8 * MIB,
                seconds: 4,
            },
        ],
    );
    let id = add(&service, "/a.zip", StartMode::Now).await.id;
    until(&service, &id, |s| s.downloaded_bytes >= 2 * MIB).await;
    let paused = service.pause(IdRequest { id: id.clone() }).await.unwrap();
    assert_eq!(paused.status, DownloadStatus::Paused);
    // La tâche s'arrête ; la progression synchronisée reste.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let kept = get(&service, &id).await;
    assert!(kept.downloaded_bytes >= 2 * MIB, "{kept:?}");
    assert_eq!(fake.book(|book| (book.active, book.cancelled)), (0, 1));
    service.start(IdRequest { id: id.clone() }).await.unwrap();
    let done = status(&service, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, 8 * MIB);
    let starts = fake.starts();
    assert_eq!(starts.len(), 2);
    assert!(starts[1].1 >= 2 * MIB, "reprise depuis zéro : {starts:?}");
    assert_eq!(files_ending(dir.path(), ".part"), Vec::<PathBuf>::new());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn svc_03_classifies_links_before_downloading() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let classify = |url: &str| {
        service.classify(tresse_api::ClassifyRequest {
            url: url.to_owned(),
        })
    };
    let video = classify("https://www.youtube.com/watch?v=abc")
        .await
        .unwrap();
    assert_eq!(video.kind, LinkKind::Media);
    let stream = classify("https://cdn.exemple.org/live/index.m3u8")
        .await
        .unwrap();
    assert_eq!(stream.kind, LinkKind::Media);
    let film = classify("https://exemple.org/films/vacances%202026.mkv")
        .await
        .unwrap();
    assert_eq!(
        (film.kind, film.category, film.file_name.as_deref()),
        (LinkKind::File, Category::Videos, Some("vacances 2026.mkv"))
    );
    let page = classify("https://exemple.org/telechargements/")
        .await
        .unwrap();
    assert_eq!((page.category, page.file_name), (Category::Other, None));
    assert!(classify("ftp://exemple.org/a.zip").await.is_err());
    // Rien n'a été téléchargé pour classer.
    assert_eq!(fake.starts(), Vec::new());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_04_interrupted_download_restarts_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script(
        "/coupe.zip",
        &[
            Step::Cut {
                size: 4 * MIB,
                bytes: MIB,
            },
            Step::Complete {
                size: 4 * MIB,
                seconds: 2,
            },
        ],
    );
    let id = add(&service, "/coupe.zip", StartMode::Now).await.id;
    let waiting = status(&service, &id, DownloadStatus::Retrying).await;
    assert!(waiting.retry_at.is_some(), "{waiting:?}");
    let failure = waiting.failure.unwrap();
    assert_eq!((failure.kind, failure.attempts), (FailureKind::Timeout, 1));
    let done = status(&service, &id, DownloadStatus::Completed).await;
    assert_eq!(done.failure, None);
    let starts = fake.starts();
    assert_eq!(starts.len(), 2);
    assert!(starts[1].1 >= MIB, "{starts:?}");
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_05_missing_file_fails_at_once_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut events = service.subscribe().await.unwrap().events;
    fake.script("/absent.zip", &[Step::Http(404), Step::Http(404)]);
    let id = add(&service, "/absent.zip", StartMode::Now).await.id;
    let failed = status(&service, &id, DownloadStatus::Failed).await;
    let failure = failed.failure.unwrap();
    assert_eq!(failure.kind, FailureKind::NotFound);
    assert!(failure.message.contains("404"), "{}", failure.message);
    assert_eq!(failure.attempts, 1);
    assert_eq!(fake.starts().len(), 1);
    let mut announced = false;
    while let Ok(event) = events.try_recv() {
        announced |=
            matches!(event, BackendEvent::DownloadFailed { id: ref failed, .. } if *failed == id);
    }
    assert!(announced, "événement downloadFailed attendu");
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_06_gives_up_after_the_allowed_attempts() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut settings = service.settings().await.unwrap();
    settings.max_retries = 2;
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    fake.script("/sature.zip", &[Step::Http(503); 6]);
    let id = add(&service, "/sature.zip", StartMode::Now).await.id;
    let failed = status(&service, &id, DownloadStatus::Failed).await;
    let failure = failed.failure.unwrap();
    assert_eq!((failure.kind, failure.attempts), (FailureKind::Busy, 3));
    assert_eq!(fake.starts().len(), 3);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_07_pausing_cancels_the_planned_retry() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script("/b.zip", &[Step::Http(503)]);
    let id = add(&service, "/b.zip", StartMode::Now).await.id;
    status(&service, &id, DownloadStatus::Retrying).await;
    let paused = service.pause(IdRequest { id: id.clone() }).await.unwrap();
    assert_eq!(
        (paused.status, paused.retry_at),
        (DownloadStatus::Paused, None)
    );
    tokio::time::sleep(Duration::from_secs(300)).await;
    assert_eq!(get(&service, &id).await.status, DownloadStatus::Paused);
    assert_eq!(fake.starts().len(), 1);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_08_download_started_before_confirmation_stays_out_of_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut events = service.subscribe().await.unwrap().events;
    fake.script("/capture.iso", &[Step::Hang { size: 32 * MIB }]);
    let pending = capture(&service, "/capture.iso").await;
    assert_eq!(pending.status, DownloadStatus::PendingConfirmation);
    until(&service, &pending.id, |s| s.downloaded_bytes > 0).await;
    let list = || {
        service.list(tresse_api::ListRequest {
            filter: None,
            offset: None,
            limit: None,
        })
    };
    assert_eq!(list().await.unwrap().total, 0);
    let mut seen = Vec::new();
    while let Ok(event) = events.try_recv() {
        seen.push(event);
    }
    match seen.first() {
        Some(BackendEvent::CaptureRequested { source, .. }) => {
            assert_eq!(source.site_host.as_deref(), Some("exemple.org"));
            assert_eq!(source.page_title.as_deref(), Some("Page d'exemple"));
        }
        other => panic!("{other:?}"),
    }
    assert!(
        !seen.iter().any(|event| matches!(
            event,
            BackendEvent::DownloadAdded { .. } | BackendEvent::DownloadChanged { .. }
        )),
        "{seen:?}"
    );
    let confirmed = service
        .confirm(ConfirmRequest {
            id: pending.id.clone(),
            save_dir: None,
            file_name: None,
        })
        .await
        .unwrap();
    assert_eq!(confirmed.status, DownloadStatus::Downloading);
    assert_eq!(list().await.unwrap().total, 1);
    assert_eq!(
        fake.starts().len(),
        1,
        "le transfert continue, sans repartir"
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_pending_capture_retries_by_itself_while_the_window_waits() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script(
        "/instable.iso",
        &[
            Step::Http(503),
            Step::Complete {
                size: 2 * MIB,
                seconds: 2,
            },
        ],
    );
    capture(&service, "/instable.iso").await;
    wait_files(dir.path(), "instable.iso", 1).await;
    assert_eq!(fake.starts().len(), 2);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_capture_cut_before_any_progress_comes_back_with_its_size() {
    // Arrêt avant la première progression enregistrée : la taille annoncée par le serveur est
    // gardée, la capture revient en pause avec elle (avant : taille inconnue).
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    fake.script("/coupee.iso", &[Step::Stuck { size: 754 * MIB }]);
    let (service, actor) = launch(dir.path(), &fake);
    let pending = capture(&service, "/coupee.iso").await;
    until(&service, &pending.id, |s| s.total_bytes == Some(754 * MIB)).await;
    service.shutdown().await.unwrap();
    actor.await.unwrap();

    let (service, actor) = launch(dir.path(), &fake);
    let back = service.get(IdRequest { id: pending.id }).await.unwrap();
    assert_eq!(back.status, DownloadStatus::Paused);
    assert_eq!(back.total_bytes, Some(754 * MIB));
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_01_browser_cookies_are_never_written_to_disk() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script("/session.iso", &[Step::Hang { size: 8 * MIB }]);
    // L'aide `capture` envoie le cookie "session=secrete".
    let pending = capture(&service, "/session.iso").await;
    until(&service, &pending.id, |s| s.downloaded_bytes > 0).await;
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        let path = entry.path();
        if path.is_file() {
            let bytes = std::fs::read(&path).unwrap();
            let found = bytes.windows(7).any(|window| window == b"secrete");
            assert!(!found, "cookie écrit dans {}", path.display());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn rel_09_cancelled_confirmation_deletes_the_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script("/annule.iso", &[Step::Hang { size: 32 * MIB }]);
    let pending = capture(&service, "/annule.iso").await;
    until(&service, &pending.id, |s| s.downloaded_bytes > 0).await;
    assert_eq!(files_ending(dir.path(), ".part").len(), 1);
    service
        .cancel_pending(IdRequest {
            id: pending.id.clone(),
        })
        .await
        .unwrap();
    wait_files(dir.path(), ".part", 0).await;
    assert!(service.get(IdRequest { id: pending.id }).await.is_err());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_10_folder_and_name_can_change_while_downloading() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script(
        "/rapport.pdf",
        &[Step::Complete {
            size: 4 * MIB,
            seconds: 20,
        }],
    );
    let id = add(&service, "/rapport.pdf", StartMode::Now).await.id;
    until(&service, &id, |s| s.downloaded_bytes > 0).await;
    let elsewhere = dir.path().join("Ailleurs");
    let moved = service
        .move_download(MoveRequest {
            id: id.clone(),
            save_dir: elsewhere.to_string_lossy().into_owned(),
            file_name: Some("bilan.pdf".to_owned()),
        })
        .await
        .unwrap();
    assert_eq!(moved.file_name.as_deref(), Some("bilan.pdf"));
    let done = status(&service, &id, DownloadStatus::Completed).await;
    assert_eq!(done.save_dir, elsewhere.to_string_lossy());
    assert_eq!(done.file_name.as_deref(), Some("bilan.pdf"));
    assert_eq!(
        std::fs::metadata(elsewhere.join("bilan.pdf"))
            .unwrap()
            .len(),
        4 * MIB
    );
    assert_eq!(files_ending(dir.path(), ".pdf").len(), 1);
    assert_eq!(files_ending(dir.path(), ".part"), Vec::<PathBuf>::new());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_11_completed_file_is_moved_when_confirmed_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    fake.script(
        "/photo.png",
        &[Step::Complete {
            size: MIB,
            seconds: 1,
        }],
    );
    let pending = capture(&service, "/photo.png").await;
    // Terminé pendant que la fenêtre de capture attend : le fichier est en place et le service le
    // sait (le fichier peut apparaître juste avant l'état "terminé").
    wait_files(dir.path(), "photo.png", 1).await;
    let mut finished = false;
    for _ in 0..200 {
        let snapshot = service
            .get(IdRequest {
                id: pending.id.clone(),
            })
            .await
            .unwrap();
        if snapshot.completed_at.is_some() {
            finished = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(finished, "fin du téléchargement jamais enregistrée");
    let elsewhere = dir.path().join("Choisi");
    let confirmed = service
        .confirm(ConfirmRequest {
            id: pending.id.clone(),
            save_dir: Some(elsewhere.to_string_lossy().into_owned()),
            file_name: None,
        })
        .await
        .unwrap();
    assert_eq!(confirmed.status, DownloadStatus::Completed);
    assert_eq!(confirmed.save_dir, elsewhere.to_string_lossy());
    assert!(elsewhere.join("photo.png").is_file());
    assert_eq!(files_ending(dir.path(), "photo.png").len(), 1);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_23_all_cancellations_release_everything_within_five_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut ids = Vec::new();
    for n in 0..3 {
        let path = format!("/actif{n}.iso");
        fake.script(&path, &[Step::Hang { size: 64 * MIB }]);
        ids.push(add(&service, &path, StartMode::Now).await.id);
    }
    fake.script("/capture.iso", &[Step::Hang { size: 64 * MIB }]);
    let pending = capture(&service, "/capture.iso").await.id;
    for id in ids.iter().chain([&pending]) {
        until(&service, id, |s| s.downloaded_bytes >= 4 * MIB).await;
    }
    let started = std::time::Instant::now();
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(fake.book(|book| (book.active, book.cancelled)), (0, 4));
    assert!(service.info().await.is_err(), "le service ne répond plus");
    // Progression gardée pour chacun, au redémarrage.
    let (service, actor) = launch(dir.path(), &fake);
    for id in ids.iter().chain([&pending]) {
        let again = get(&service, id).await;
        assert_eq!(again.status, DownloadStatus::Paused);
        assert!(again.downloaded_bytes >= 4 * MIB, "{again:?}");
    }
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn two_hundred_simultaneous_adds_from_four_tasks_stay_consistent() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut tasks = Vec::new();
    for task in 0..4 {
        let service = service.clone();
        tasks.push(tokio::spawn(async move {
            let mut ids = Vec::new();
            for n in 0..50 {
                let path = format!("/lot{task}-{n}.bin");
                ids.push(add(&service, &path, StartMode::Now).await.id);
            }
            ids
        }));
    }
    let mut ids = HashSet::new();
    for task in tasks {
        ids.extend(task.await.unwrap());
    }
    assert_eq!(ids.len(), 200);
    for id in &ids {
        status(&service, id, DownloadStatus::Completed).await;
    }
    assert!(fake.book(|book| book.max_active) <= 3);
    assert_eq!(fake.starts().len(), 200);
    assert_eq!(files_ending(dir.path(), ".bin").len(), 200);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn speed_limit_reaches_the_runner_and_settings_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let mut settings = service.settings().await.unwrap();
    settings.speed_limit_bytes_per_second = Some(512 * 1024);
    settings.max_concurrent_downloads = 5;
    service
        .update_settings(UpdateSettingsRequest {
            settings: settings.clone(),
        })
        .await
        .unwrap();
    assert_eq!(
        fake.book(|book| book.limit),
        Some(SpeedLimit::from_bytes_per_second(512 * 1024))
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    let (service, actor) = launch(dir.path(), &fake);
    assert_eq!(service.settings().await.unwrap(), settings);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_07_the_origin_setting_reaches_the_engine() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let before = add(&service, "/avant.zip", StartMode::Now).await;
    status(&service, &before.id, DownloadStatus::Completed).await;

    let mut settings = service.settings().await.unwrap();
    assert!(!settings.record_origin_url, "non par défaut");
    settings.record_origin_url = true;
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    let after = add(&service, "/apres.zip", StartMode::Now).await;
    status(&service, &after.id, DownloadStatus::Completed).await;

    assert_eq!(
        fake.origins(),
        [
            ("/avant.zip".to_owned(), OriginNote::MarkOnly),
            ("/apres.zip".to_owned(), OriginNote::WithAttributes),
        ]
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_27_an_address_already_in_the_list_is_found_instead_of_duplicated() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    for path in ["/a.zip", "/c.zip"] {
        fake.script(path, &[Step::Hang { size: 8 * MIB }]);
    }
    let (service, actor) = launch(dir.path(), &fake);
    let first = add(&service, "/a.zip", StartMode::Paused).await;
    let latest = add(&service, "/a.zip", StartMode::Paused).await;
    add(&service, "/b.zip", StartMode::Paused).await;
    let pending = capture(&service, "/c.zip").await;

    let urls = [
        " https://exemple.org/a.zip ",
        "https://exemple.org/c.zip",
        "pas une adresse",
        "https://exemple.org/nouveau.iso",
    ];
    let found = service
        .find_by_address(FindByAddressRequest {
            urls: urls.iter().map(|&u| u.to_owned()).collect(),
        })
        .await
        .unwrap()
        .found;
    // Le plus récent de l'adresse, tel que saisi ; jamais une capture en attente.
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].url, urls[0]);
    assert_eq!(found[0].download.id, latest.id);
    assert_ne!(found[0].download.id, first.id);

    // Capture d'une adresse déjà dans la liste : l'autre téléchargement est proposé.
    let again = capture(&service, "/a.zip").await;
    let same = service
        .find_same_address(IdRequest { id: again.id })
        .await
        .unwrap()
        .found;
    assert_eq!(same.len(), 1);
    assert_eq!(same[0].download.id, latest.id);
    assert_eq!(same[0].url, "https://exemple.org/a.zip");
    let alone = service
        .find_same_address(IdRequest { id: pending.id })
        .await
        .unwrap();
    assert_eq!(alone.found, []);

    let too_many = service
        .find_by_address(FindByAddressRequest {
            urls: vec!["https://exemple.org/x".to_owned(); tresse_api::MAX_FIND_ADDRESSES + 1],
        })
        .await;
    assert!(too_many.is_err());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

// Horloge réelle : l'heure programmée est une heure murale (Tokio en pause ne l'avance pas).
#[tokio::test]
async fn new_28_the_queue_starts_at_the_scheduled_time_and_the_schedule_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    let later = add(&service, "/plus-tard.zip", StartMode::Paused).await;

    // Programmé dans une heure : gardé après un redémarrage, sans rien lancer.
    let hour = (jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1)).to_string();
    let set = service
        .set_schedule(ScheduleRequest {
            at: Some(hour.clone()),
        })
        .await
        .unwrap();
    assert_eq!(set.at.as_deref(), Some(hour.as_str()));
    assert!(
        service
            .set_schedule(ScheduleRequest {
                at: Some("hier".to_owned())
            })
            .await
            .is_err()
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    let (service, actor) = launch(dir.path(), &fake);
    assert_eq!(service.schedule().await.unwrap().at, Some(hour));
    assert_eq!(
        service
            .get(IdRequest {
                id: later.id.clone()
            })
            .await
            .unwrap()
            .status,
        DownloadStatus::Paused
    );

    // Dans une seconde : la file repart, la programmation s'efface.
    let mut events = service.subscribe().await.unwrap().events;
    let soon = (jiff::Timestamp::now() + jiff::SignedDuration::from_secs(1)).to_string();
    service
        .set_schedule(ScheduleRequest { at: Some(soon) })
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(BackendEvent::ScheduleChanged { at: None }) = events.recv().await {
                return;
            }
        }
    })
    .await
    .unwrap();
    let status = service
        .get(IdRequest { id: later.id })
        .await
        .unwrap()
        .status;
    assert_ne!(status, DownloadStatus::Paused);
    assert_eq!(service.schedule().await.unwrap().at, None);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn ui_07_a_copied_link_is_proposed_unless_disabled_or_already_downloading() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    fake.script("/en-cours.zip", &[Step::Hang { size: 8 * MIB }]);
    let (service, actor) = launch(dir.path(), &fake);
    let mut events = service.subscribe().await.unwrap().events;
    let busy = add(&service, "/en-cours.zip", StartMode::Now).await;
    status(&service, &busy.id, DownloadStatus::Downloading).await;

    for text in [
        "https://exemple.org/en-cours.zip",
        "bonjour",
        "https://exemple.org/nouveau.iso",
    ] {
        service.clipboard_text(text.to_owned()).await.unwrap();
    }
    let mut settings = service.settings().await.unwrap();
    settings.monitor_clipboard = false;
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    service
        .clipboard_text("https://exemple.org/autre.iso".to_owned())
        .await
        .unwrap();

    let mut proposed = Vec::new();
    while let Ok(event) = events.try_recv() {
        if let BackendEvent::ClipboardLink { url, kind, .. } = event {
            assert_eq!(kind, LinkKind::File);
            proposed.push(url);
        }
    }
    assert_eq!(proposed, ["https://exemple.org/nouveau.iso"]);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}
