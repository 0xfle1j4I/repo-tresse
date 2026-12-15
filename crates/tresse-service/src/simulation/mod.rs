//! Backend de simulation : des téléchargements factices qui respectent le contrat, sans réseau ni
//! disque (tâche T3.8).
//!
//! Il sert à développer et tester l'interface avant le moteur réel. Des mots dans l'adresse
//! choisissent un scénario : `lent`, `coupure` (coupure à 40 % puis reprise), `expire` (lien expiré
//! à 35 %), `introuvable` (404 immédiat). `simulateBrowserRequest` imite l'extension du navigateur.

mod model;
mod seed;

use std::future::Future;
use std::path::PathBuf;

use tokio::sync::{broadcast, mpsc};
use tokio::time::{Instant, MissedTickBehavior};
use tresse_api::{
    API_VERSION, Affected, AnalysisScope, ApiError, AppInfo, BackendEvent, BackendMode,
    BrowserStatus, CaptureSource, Category, Compatibility, ConfirmRequest, DownloadId,
    DownloadKind, DownloadSnapshot, DownloadStatus, ErrorCode, FoundDownloads, IdRequest, LinkItem,
    ListPage, MediaInfo, MediaQuality, MissingFiles, MoveRequest, Platform, PlaylistEntry,
    PlaylistInfo, QualitiesByFormat, QualityChoice, RemoveRequest, Schedule, Settings,
    SimulatedRequest, StartMode, Subtitles, ThemePreference, ToolState, ToolStatus, ToolsStatus,
};

use crate::handle::{CaptureRequest, Command, Reply, ServiceHandle, Subscription};
use crate::rng::{Rng, fnv1a};
use crate::rules::{category_folder, category_of, parse_http_url, sanitize_file_name};
use model::{Behavior, SimDownload, Spec, TICK, Transition};
pub use seed::Scenario;

/// Capacité de la boîte aux lettres de l'acteur.
const COMMAND_CAPACITY: usize = 256;
/// Capacité du canal d'événements ; un abonné trop lent reçoit `Lagged` et se resynchronise.
const EVENT_CAPACITY: usize = 1024;
const MIB: u64 = 1024 * 1024;

/// Réglages de la simulation.
#[derive(Debug, Clone)]
pub struct Config {
    /// Données de départ.
    pub scenario: Scenario,
    /// Graine des vitesses factices (mêmes valeurs à chaque exécution).
    pub seed: u64,
    /// Dossier principal affiché (Téléchargements/Tresse).
    pub download_root: PathBuf,
}

/// Démarre la simulation : renvoie la poignée et la tâche de l'acteur, à lancer par l'appelant
/// sur son exécuteur (Tauri ou Tokio).
pub fn start(config: &Config) -> (ServiceHandle, impl Future<Output = ()> + Send + 'static) {
    let (tx, rx) = mpsc::channel(COMMAND_CAPACITY);
    let (events, _) = broadcast::channel(EVENT_CAPACITY);
    let simulation = Simulation::new(config, events);
    (ServiceHandle::new(tx), simulation.run(rx))
}

#[derive(Debug)]
struct ToolsInstall {
    index: usize,
    downloaded: u64,
}

const TOOLS: [(&str, u64, &str); 3] = [
    ("yt-dlp", 18 * MIB, "simulé"),
    ("Deno", 45 * MIB, "simulé"),
    ("ffmpeg", 95 * MIB, "simulé"),
];

struct Simulation {
    events: broadcast::Sender<BackendEvent>,
    downloads: Vec<SimDownload>,
    settings: Settings,
    tools: Vec<ToolStatus>,
    install: Option<ToolsInstall>,
    rng: Rng,
    counter: u64,
    /// Départ programmé, gardé tel quel (la simulation ne le déclenche pas).
    schedule: Option<String>,
}

fn answer<T>(reply: Reply<T>, value: Result<T, ApiError>) {
    // Le demandeur a abandonné (fenêtre fermée) : rien à faire.
    let _ = reply.send(value);
}

fn default_settings(root: &std::path::Path) -> Settings {
    Settings {
        max_concurrent_downloads: 3,
        connections_per_download: 8,
        speed_limit_bytes_per_second: None,
        default_save_directory: root.to_string_lossy().into_owned(),
        sort_by_category: true,
        media_quality: MediaQuality::Best,
        media_compatibility: Compatibility::Compatible,
        media_subtitles: Subtitles::None,
        playlist_subfolder: true,
        cookies_from_browser: None,
        monitor_clipboard: true,
        auto_retry: true,
        max_retries: 20,
        start_before_confirmation: true,
        show_progress_window: true,
        start_with_system: false,
        record_origin_url: false,
        check_updates: true,
        test_versions: false,
        show_completed_window: true,
        show_failure_window: true,
        theme: ThemePreference::System,
    }
}

impl Simulation {
    fn new(config: &Config, events: broadcast::Sender<BackendEvent>) -> Self {
        let mut seeder = seed::Seeder {
            root: &config.download_root,
            wall: jiff::Timestamp::now(),
            now: Instant::now(),
            counter: 0,
        };
        let downloads = seed::seed(config.scenario, &mut seeder);
        let counter = seeder.counter;
        Self {
            events,
            downloads,
            settings: default_settings(&config.download_root),
            tools: TOOLS
                .iter()
                .map(|(name, _, _)| ToolStatus {
                    name: (*name).to_owned(),
                    state: ToolState::Missing,
                    version: None,
                })
                .collect(),
            install: None,
            rng: Rng::new(config.seed),
            counter,
            schedule: None,
        }
    }

    async fn run(mut self, mut rx: mpsc::Receiver<Command>) {
        let mut ticker = tokio::time::interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                command = rx.recv() => match command {
                    Some(Command::Shutdown(reply)) => {
                        // Rien d'écrit sur le disque : l'arrêt est immédiat.
                        answer(reply, Ok(()));
                        break;
                    }
                    Some(command) => self.handle(command),
                    None => break,
                },
                now = ticker.tick() => self.tick(now),
            }
        }
    }

    fn schedule(&self) -> Schedule {
        Schedule {
            at: self.schedule.clone(),
        }
    }

    /// Départ programmé : gardé et annoncé, jamais déclenché en simulation.
    fn set_schedule(&mut self, at: Option<String>) -> Schedule {
        self.schedule = at;
        self.emit(BackendEvent::ScheduleChanged {
            at: self.schedule.clone(),
        });
        self.schedule()
    }

    fn emit(&self, event: BackendEvent) {
        // Aucun abonné (aucune fenêtre ouverte) : l'événement n'intéresse personne.
        let _ = self.events.send(event);
    }

    fn position(&self, id: &DownloadId) -> Result<usize, ApiError> {
        self.downloads
            .iter()
            .position(|d| &d.snap.id == id)
            .ok_or_else(ApiError::not_found)
    }

    fn emit_transitions(&self, index: usize, transitions: Vec<Transition>) {
        let Some(download) = self.downloads.get(index) else {
            return;
        };
        for transition in transitions {
            match transition {
                Transition::Changed if download.pending => {}
                Transition::Changed => self.emit(BackendEvent::DownloadChanged {
                    download: download.snapshot(),
                }),
                Transition::Finished => self.emit(BackendEvent::DownloadFinished {
                    id: download.snap.id.clone(),
                }),
                Transition::Failed(failure) => {
                    self.emit(BackendEvent::DownloadFailed {
                        id: download.snap.id.clone(),
                        failure,
                    });
                }
            }
        }
    }

    /// Abonnement : la liste (hors captures en attente), puis les événements.
    fn subscription(&self) -> Subscription {
        Subscription {
            snapshot: self
                .downloads
                .iter()
                .filter(|d| !d.pending)
                .map(SimDownload::snapshot)
                .collect(),
            events: self.events.subscribe(),
        }
    }

    /// Une vraie analyse prend du temps : la fenêtre doit afficher son attente.
    fn analyze_later(request: &tresse_api::AnalyzeRequest, reply: Reply<tresse_api::MediaInfo>) {
        match analyze(&request.url, request.scope) {
            Ok(info) => {
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                    answer(reply, Ok(info));
                });
            }
            Err(error) => answer(reply, Err(error)),
        }
    }

    /// Lien copié (UI-07) : proposé s'il ressemble à un téléchargement et que la surveillance est
    /// activée.
    fn on_clipboard(&self, text: &str) {
        if self.settings.monitor_clipboard
            && let Some(proposal) = crate::clipboard::proposal(text)
        {
            self.emit(proposal.event());
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Info(reply) => answer(reply, Ok(info())),
            Command::List(request, reply) => answer(reply, Ok(self.list(&request))),
            Command::Get(IdRequest { id }, reply) => {
                let result = self.position(&id).and_then(|i| self.snapshot_at(i));
                answer(reply, result);
            }
            Command::Add(request, reply) => {
                let result = self.add_file(
                    &request.url,
                    request.save_dir.as_deref(),
                    request.file_name.as_deref(),
                    request.start_mode,
                );
                answer(reply, result);
            }
            Command::AddMedia(request, reply) => answer(reply, self.add_media(&request)),
            Command::Classify(request, reply) => {
                answer(reply, crate::contract::classify(&request.url));
            }
            Command::Analyze(request, reply) => Self::analyze_later(&request, reply),
            Command::Prepare(_, reply) => {
                let _ = reply.send(Ok(()));
            }
            Command::Start(IdRequest { id }, reply) => answer(
                reply,
                self.change(
                    &id,
                    SimDownload::restart,
                    "Ce téléchargement est déjà en cours ou terminé.",
                ),
            ),
            Command::Pause(IdRequest { id }, reply) => answer(
                reply,
                self.change(
                    &id,
                    SimDownload::pause,
                    "Ce téléchargement n'est pas en cours.",
                ),
            ),
            Command::StartAll(reply) => answer(reply, Ok(self.change_all(SimDownload::restart))),
            Command::PauseAll(reply) => answer(reply, Ok(self.change_all(SimDownload::pause))),
            Command::Remove(request, reply) => answer(reply, self.remove(&request)),
            // Rien n'est écrit sur le disque en simulation : aucun fichier ne peut disparaître.
            Command::MissingFiles(reply) => answer(reply, Ok(MissingFiles { ids: Vec::new() })),
            // Les éléments simulés ne gardent pas leur adresse : jamais de doublon repéré.
            Command::FindByAddress(_, reply) | Command::FindSameAddress(_, reply) => {
                answer(reply, Ok(FoundDownloads { found: Vec::new() }));
            }
            Command::GetSchedule(reply) => answer(reply, Ok(self.schedule())),
            // Simulation : aucune liste de versions interrogée, l'application est à jour (NEW-29).
            Command::CheckUpdate(_, reply) => answer(
                reply,
                Ok(tresse_api::UpdateStatus {
                    current: env!("CARGO_PKG_VERSION").to_owned(),
                    checked_at: None,
                    available: None,
                }),
            ),
            Command::SetSchedule(request, reply) => {
                answer(reply, Ok(self.set_schedule(request.at)));
            }
            Command::Confirm(request, reply) => answer(reply, self.confirm(&request)),
            Command::CancelPending(IdRequest { id }, reply) => {
                answer(reply, self.cancel_pending(&id));
            }
            Command::Move(request, reply) => answer(reply, self.move_download(&request)),
            Command::Settings(reply) => answer(reply, Ok(self.settings.clone())),
            Command::UpdateSettings(request, reply) => {
                answer(reply, self.update_settings(request.settings));
            }
            Command::ToolsStatus(reply) => answer(
                reply,
                Ok(ToolsStatus {
                    components: self.tools.clone(),
                }),
            ),
            Command::InstallTools(reply) => {
                self.install_tools();
                answer(reply, Ok(()));
            }
            Command::BrowserStatus(reply) => {
                answer(
                    reply,
                    Ok(BrowserStatus {
                        host_registered: false,
                        last_contact: None,
                    }),
                );
            }
            Command::Simulate(request, reply) => answer(reply, self.simulate(request.kind)),
            Command::Capture(request, reply) => answer(reply, self.capture(&request)),
            Command::Announce(event, reply) => {
                self.emit(*event);
                answer(reply, Ok(()));
            }
            // La simulation imite l'extension : rien à noter. L'arrêt est traité par la boucle de
            // l'acteur, qui s'arrête ensuite.
            Command::Browser(_, reply) | Command::Shutdown(reply) => answer(reply, Ok(())),
            Command::Clipboard(text, reply) => {
                self.on_clipboard(&text);
                answer(reply, Ok(()));
            }
            Command::Subscribe(reply) => answer(reply, Ok(self.subscription())),
        }
    }

    fn snapshot_at(&self, index: usize) -> Result<DownloadSnapshot, ApiError> {
        self.downloads
            .get(index)
            .map(SimDownload::snapshot)
            .ok_or_else(ApiError::not_found)
    }

    fn list(&self, request: &tresse_api::ListRequest) -> ListPage {
        crate::contract::page(
            self.downloads
                .iter()
                .rev()
                .filter(|d| !d.pending)
                .map(SimDownload::snapshot),
            request,
        )
    }

    fn next_id(&mut self) -> DownloadId {
        self.counter = self.counter.saturating_add(1);
        DownloadId(uuid::Uuid::new_v4().to_string())
    }

    /// Dossier de destination : choisi à la main, sinon sous-dossier de la catégorie.
    fn target_dir(&self, chosen: Option<&str>, category: Category) -> Result<String, ApiError> {
        match chosen.map(str::trim) {
            Some("") => Err(ApiError::invalid("saveDir", "Choisissez un dossier.")),
            Some(dir) => Ok(dir.to_owned()),
            None if self.settings.sort_by_category => {
                Ok(PathBuf::from(&self.settings.default_save_directory)
                    .join(category_folder(category))
                    .to_string_lossy()
                    .into_owned())
            }
            None => Ok(self.settings.default_save_directory.clone()),
        }
    }

    /// "nom.ext", puis "nom (1).ext"... parmi les téléchargements du même dossier (ENG-07).
    fn unique_name(&self, dir: &str, name: &str) -> String {
        let taken = |candidate: &str| {
            self.downloads
                .iter()
                .any(|d| d.snap.save_dir == dir && d.snap.file_name.as_deref() == Some(candidate))
        };
        if !taken(name) {
            return name.to_owned();
        }
        let (stem, ext) = match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
            _ => (name, None),
        };
        // Borné : au-delà de 10 000 homonymes, un suffixe unique tranche.
        (1u32..=10_000)
            .map(|n| {
                ext.map_or_else(
                    || format!("{stem} ({n})"),
                    |ext| format!("{stem} ({n}).{ext}"),
                )
            })
            .find(|candidate| !taken(candidate))
            .unwrap_or_else(|| format!("{stem} ({})", uuid::Uuid::new_v4().simple()))
    }

    fn base_snapshot(
        &mut self,
        display_name: String,
        host: String,
        kind: DownloadKind,
        category: Category,
        save_dir: String,
    ) -> DownloadSnapshot {
        DownloadSnapshot {
            id: self.next_id(),
            display_name,
            source_host: host,
            unencrypted: false,
            local_network: false,
            kind,
            category,
            status: DownloadStatus::Queued,
            status_detail: None,
            save_dir,
            file_name: None,
            total_bytes: None,
            downloaded_bytes: 0,
            speed_bytes_per_second: None,
            eta_seconds: None,
            resumable: true,
            segments: None,
            retry_at: None,
            failure: None,
            created_at: model::stamp(jiff::Timestamp::now()),
            completed_at: None,
        }
    }

    fn new_file(
        &mut self,
        url: &str,
        save_dir: Option<&str>,
        file_name: Option<&str>,
    ) -> Result<SimDownload, ApiError> {
        let parsed = parse_http_url(url)?;
        let name = file_name
            .map(sanitize_file_name)
            .or(parsed.file_name)
            .unwrap_or_else(|| sanitize_file_name(&parsed.host));
        let category = category_of(&name);
        let dir = self.target_dir(save_dir, category)?;
        let name = self.unique_name(&dir, &name);
        let hash = fnv1a(url);
        let total = match category {
            Category::Archives | Category::Programs | Category::Videos => (64 + hash % 1500) * MIB,
            Category::Music => (4 + hash % 60) * MIB,
            _ => (1 + hash % 30) * MIB,
        };
        let mut snap =
            self.base_snapshot(name.clone(), parsed.host, DownloadKind::File, category, dir);
        snap.file_name = Some(name);
        let connections = u16::from(self.settings.connections_per_download);
        let base_speed = self.rng.between(3 * MIB, 9 * MIB);
        Ok(SimDownload::new(Spec {
            snap,
            total,
            connections,
            base_speed,
            behavior: Behavior::from_url(url),
            seed: hash,
        }))
    }

    fn add_file(
        &mut self,
        url: &str,
        save_dir: Option<&str>,
        file_name: Option<&str>,
        start: StartMode,
    ) -> Result<DownloadSnapshot, ApiError> {
        let mut download = self.new_file(url, save_dir, file_name)?;
        if start == StartMode::Paused {
            // Ajouté en pause : aucun abonné ne connaît encore ce téléchargement.
            let _ = download.pause();
        }
        let snapshot = download.snapshot();
        self.downloads.push(download);
        self.emit(BackendEvent::DownloadAdded {
            download: snapshot.clone(),
        });
        Ok(snapshot)
    }

    fn add_media(
        &mut self,
        request: &tresse_api::AddMediaRequest,
    ) -> Result<DownloadSnapshot, ApiError> {
        let parsed = parse_http_url(&request.url)?;
        let audio = request.options.quality.is_audio_only();
        let category = if audio {
            Category::Music
        } else {
            Category::Videos
        };
        let dir = self.target_dir(request.save_dir.as_deref(), category)?;
        let title = request
            .options
            .title
            .as_deref()
            .map_or_else(|| format!("Vidéo de {}", parsed.host), sanitize_file_name);
        let hash = fnv1a(&request.url);
        let total = estimate(request.options.quality, 600);
        let snap = self.base_snapshot(title, parsed.host, DownloadKind::Media, category, dir);
        let base_speed = self.rng.between(2 * MIB, 6 * MIB);
        let mut download = SimDownload::new(Spec {
            snap,
            total,
            connections: 1,
            base_speed,
            behavior: Behavior::from_url(&request.url),
            seed: hash,
        });
        if request.start_mode == StartMode::Paused {
            // Ajouté en pause : aucun abonné ne connaît encore ce téléchargement.
            let _ = download.pause();
        }
        let snapshot = download.snapshot();
        self.downloads.push(download);
        self.emit(BackendEvent::DownloadAdded {
            download: snapshot.clone(),
        });
        Ok(snapshot)
    }

    fn change(
        &mut self,
        id: &DownloadId,
        action: fn(&mut SimDownload) -> Option<Transition>,
        refusal: &str,
    ) -> Result<DownloadSnapshot, ApiError> {
        let index = self.position(id)?;
        let download = self
            .downloads
            .get_mut(index)
            .ok_or_else(ApiError::not_found)?;
        match action(download) {
            Some(transition) => {
                self.emit_transitions(index, vec![transition]);
                self.snapshot_at(index)
            }
            None if download.snap.status == DownloadStatus::Completed => Err(ApiError::new(
                ErrorCode::InvalidTransition,
                "Ce téléchargement est déjà terminé.",
            )),
            None => Err(ApiError::new(ErrorCode::InvalidTransition, refusal)),
        }
    }

    fn change_all(&mut self, action: fn(&mut SimDownload) -> Option<Transition>) -> Affected {
        let mut affected = 0u32;
        for index in 0..self.downloads.len() {
            let transition = match self.downloads.get_mut(index) {
                Some(download) if !download.pending => action(download),
                _ => None,
            };
            if let Some(transition) = transition {
                affected = affected.saturating_add(1);
                self.emit_transitions(index, vec![transition]);
            }
        }
        Affected { affected }
    }

    fn remove(&mut self, request: &RemoveRequest) -> Result<(), ApiError> {
        let index = self.position(&request.id)?;
        self.downloads.remove(index);
        self.emit(BackendEvent::DownloadRemoved {
            id: request.id.clone(),
        });
        Ok(())
    }

    fn confirm(&mut self, request: &ConfirmRequest) -> Result<DownloadSnapshot, ApiError> {
        let index = self.position(&request.id)?;
        let pending = self.downloads.get(index).is_some_and(|d| d.pending);
        if !pending {
            return Err(ApiError::new(
                ErrorCode::InvalidTransition,
                "Ce téléchargement est déjà dans la liste.",
            ));
        }
        let category = self
            .downloads
            .get(index)
            .map_or(Category::Other, |d| d.snap.category);
        let new_dir = match request.save_dir.as_deref() {
            Some(dir) => Some(self.target_dir(Some(dir), category)?),
            None => None,
        };
        let new_name = request
            .file_name
            .as_deref()
            .map(sanitize_file_name)
            .filter(|n| !n.is_empty());
        let download = self
            .downloads
            .get_mut(index)
            .ok_or_else(ApiError::not_found)?;
        if let Some(dir) = new_dir {
            download.snap.save_dir = dir;
        }
        if let Some(name) = new_name {
            download.snap.display_name.clone_from(&name);
            download.snap.file_name = Some(name);
        }
        let transitions = download.confirm();
        let snapshot = download.snapshot();
        self.emit(BackendEvent::DownloadAdded {
            download: snapshot.clone(),
        });
        self.emit_transitions(
            index,
            transitions
                .into_iter()
                .filter(|t| *t != Transition::Changed)
                .collect(),
        );
        Ok(snapshot)
    }

    fn cancel_pending(&mut self, id: &DownloadId) -> Result<(), ApiError> {
        let index = self.position(id)?;
        if !self.downloads.get(index).is_some_and(|d| d.pending) {
            return Err(ApiError::new(
                ErrorCode::InvalidTransition,
                "Ce téléchargement est déjà dans la liste.",
            ));
        }
        self.downloads.remove(index);
        self.emit(BackendEvent::DownloadRemoved { id: id.clone() });
        Ok(())
    }

    fn move_download(&mut self, request: &MoveRequest) -> Result<DownloadSnapshot, ApiError> {
        let index = self.position(&request.id)?;
        let category = self
            .downloads
            .get(index)
            .map_or(Category::Other, |d| d.snap.category);
        let dir = self.target_dir(Some(&request.save_dir), category)?;
        let name = request.file_name.as_deref().map(sanitize_file_name);
        let download = self
            .downloads
            .get_mut(index)
            .ok_or_else(ApiError::not_found)?;
        download.snap.save_dir = dir;
        if let Some(name) = name {
            download.snap.display_name.clone_from(&name);
            download.snap.file_name = Some(name);
        }
        self.emit_transitions(index, vec![Transition::Changed]);
        self.snapshot_at(index)
    }

    fn update_settings(&mut self, settings: Settings) -> Result<Settings, ApiError> {
        crate::contract::check_settings(&settings)?;
        self.settings = settings.clone();
        self.emit(BackendEvent::SettingsChanged {
            settings: settings.clone(),
        });
        Ok(settings)
    }

    fn install_tools(&mut self) {
        if self.install.is_some() || self.tools.iter().all(|t| t.state == ToolState::Installed) {
            return;
        }
        for tool in &mut self.tools {
            if tool.state == ToolState::Missing {
                tool.state = ToolState::Installing;
            }
        }
        self.install = Some(ToolsInstall {
            index: 0,
            downloaded: 0,
        });
    }

    /// Fichier confié par le navigateur : en attente de confirmation, hors de la liste (REL-08).
    fn capture(&mut self, request: &CaptureRequest) -> Result<DownloadSnapshot, ApiError> {
        let start_now = self.settings.start_before_confirmation;
        let download = self
            .new_file(&request.url, None, request.file_name.as_deref())?
            .mark_pending(start_now);
        let snapshot = download.snapshot();
        self.downloads.push(download);
        let site_host = request
            .page_url
            .as_deref()
            .and_then(|page| parse_http_url(page).ok())
            .map(|page| page.host);
        self.emit(BackendEvent::CaptureRequested {
            download: snapshot.clone(),
            source: CaptureSource {
                page_title: request.page_title.clone(),
                site_host,
            },
        });
        Ok(snapshot)
    }

    fn simulate(&mut self, kind: SimulatedRequest) -> Result<(), ApiError> {
        match kind {
            SimulatedRequest::Capture => {
                self.capture(&CaptureRequest {
                    url: "https://cdimage.debian.org/debian-cd/current/amd64/iso-cd/debian-13-amd64-netinst.iso".to_owned(),
                    page_url: Some("https://www.debian.org/distrib/".to_owned()),
                    page_title: Some("Debian -- Téléchargement".to_owned()),
                    file_name: None,
                    cookie: None,
                    user_agent: None,
                })?;
            }
            SimulatedRequest::Media => self.emit(BackendEvent::MediaRequested {
                url: "https://www.youtube.com/watch?v=exemple".to_owned(),
                page_title: Some("Conférence Rust 2026 : épisode 7 (VF) - YouTube".to_owned()),
                suggested_name: Some("Conférence Rust 2026, épisode 7 (VF)".to_owned()),
            }),
            SimulatedRequest::Links => self.emit(BackendEvent::LinksRequested {
                links: sample_links(),
                page_title: Some("Index of /pub/miroir".to_owned()),
            }),
        }
        Ok(())
    }

    fn tick(&mut self, now: Instant) {
        let wall = jiff::Timestamp::now();
        self.resume_due_retries(now);
        self.fill_queue();
        self.advance_downloads(now, wall);
        self.advance_tools();
    }

    fn resume_due_retries(&mut self, now: Instant) {
        for index in 0..self.downloads.len() {
            let due = self
                .downloads
                .get(index)
                .is_some_and(|d| d.retry_is_due(now));
            if due && let Some(download) = self.downloads.get_mut(index) {
                download.snap.status = DownloadStatus::Queued;
                download.snap.retry_at = None;
                self.emit_transitions(index, vec![Transition::Changed]);
            }
        }
    }

    /// Démarre les téléchargements en file, dans l'ordre d'ajout, sans dépasser la limite (SVC-01).
    fn fill_queue(&mut self) {
        let limit = usize::from(self.settings.max_concurrent_downloads);
        let mut active = self.downloads.iter().filter(|d| d.holds_a_slot()).count();
        for index in 0..self.downloads.len() {
            if active >= limit {
                return;
            }
            let ready = self
                .downloads
                .get(index)
                .is_some_and(|d| !d.pending && d.snap.status == DownloadStatus::Queued);
            if ready && let Some(download) = self.downloads.get_mut(index) {
                let transition = download.begin();
                active += 1;
                self.emit_transitions(index, vec![transition]);
            }
        }
    }

    fn advance_downloads(&mut self, now: Instant, wall: jiff::Timestamp) {
        let plans: Vec<u64> = self.downloads.iter_mut().map(SimDownload::plan).collect();
        let wanted: u64 = plans.iter().copied().fold(0, u64::saturating_add);
        let budget = self
            .settings
            .speed_limit_bytes_per_second
            .map(|limit| (limit / 10).max(1));
        let mut ticks = Vec::new();
        for (index, planned) in plans.into_iter().enumerate() {
            let granted = match budget {
                Some(budget) if wanted > budget && wanted > 0 => {
                    let scaled = u128::from(planned) * u128::from(budget) / u128::from(wanted);
                    u64::try_from(scaled).unwrap_or(planned)
                }
                _ => planned,
            };
            let Some(download) = self.downloads.get_mut(index) else {
                continue;
            };
            let transitions = download.advance(planned, granted, now, wall);
            if download.is_transferring() {
                ticks.push(download.tick_item());
            }
            self.emit_transitions(index, transitions);
        }
        if !ticks.is_empty() {
            self.emit(BackendEvent::Progress { items: ticks });
        }
    }

    fn advance_tools(&mut self) {
        let Some(mut install) = self.install.take() else {
            return;
        };
        let Some((name, size, version)) = TOOLS.get(install.index).copied() else {
            return;
        };
        install.downloaded = install.downloaded.saturating_add(6 * MIB).min(size);
        self.emit(BackendEvent::ToolsProgress {
            component: name.to_owned(),
            index: u32::try_from(install.index + 1).unwrap_or(u32::MAX),
            count: u32::try_from(TOOLS.len()).unwrap_or(u32::MAX),
            downloaded: install.downloaded,
            total: Some(size),
        });
        if install.downloaded >= size {
            if let Some(tool) = self.tools.get_mut(install.index) {
                tool.state = ToolState::Installed;
                tool.version = Some(version.to_owned());
            }
            install = ToolsInstall {
                index: install.index + 1,
                downloaded: 0,
            };
        }
        if install.index < TOOLS.len() {
            self.install = Some(install);
        }
    }
}

fn info() -> AppInfo {
    let platform = if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    };
    AppInfo {
        import: None,
        api_version: API_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        platform,
        mode: BackendMode::Simulation,
    }
}

/// Taille estimée d'une vidéo de `seconds` secondes selon la qualité.
fn estimate(quality: MediaQuality, seconds: u64) -> u64 {
    let kilobits_per_second: u64 = match quality {
        MediaQuality::Best | MediaQuality::P2160 => 16_000,
        MediaQuality::P1440 => 9_000,
        MediaQuality::P1080 => 5_000,
        MediaQuality::P720 => 2_600,
        MediaQuality::P480 => 1_300,
        MediaQuality::P360 => 800,
        MediaQuality::Mp3 => 192,
        MediaQuality::M4a => 128,
    };
    kilobits_per_second
        .saturating_mul(125)
        .saturating_mul(seconds)
}

fn analyze(url: &str, scope: AnalysisScope) -> Result<MediaInfo, ApiError> {
    let parsed = parse_http_url(url)?;
    let duration = 600 + fnv1a(url) % 2400;
    let qualities: Vec<QualityChoice> = [
        (MediaQuality::P2160, "2160p (4K)"),
        (MediaQuality::P1440, "1440p"),
        (MediaQuality::P1080, "1080p"),
        (MediaQuality::P720, "720p"),
        (MediaQuality::P480, "480p"),
        (MediaQuality::P360, "360p"),
        (MediaQuality::Mp3, "Audio seul, MP3"),
        (MediaQuality::M4a, "Audio seul, M4A"),
    ]
    .into_iter()
    .map(|(quality, label)| QualityChoice {
        quality,
        label: label.to_owned(),
        estimated_bytes: Some(estimate(quality, duration)),
    })
    .collect();
    let playlist = (scope == AnalysisScope::Playlist).then(|| PlaylistInfo {
        title: "Conférence Rust 2026 (playlist)".to_owned(),
        entries: (1..=12)
            .map(|index| PlaylistEntry {
                index,
                title: format!("Conférence Rust 2026, épisode {index} (VF)"),
                url: format!("https://{}/watch?v=exemple{index}", parsed.host),
                duration_seconds: Some(1200 + u64::from(index) * 37),
            })
            .collect(),
    });
    Ok(MediaInfo {
        title: "Conférence Rust 2026, épisode 7 (VF)".to_owned(),
        site: parsed.host,
        duration_seconds: Some(duration),
        qualities_by_format: Some(QualitiesByFormat {
            // Comme sur YouTube : pas de H.264 au-delà du 1080p.
            compatible: qualities
                .iter()
                .filter(|q| !matches!(q.quality, MediaQuality::P2160 | MediaQuality::P1440))
                .cloned()
                .collect(),
            best_quality: qualities.clone(),
        }),
        qualities,
        playlist,
    })
}

fn sample_links() -> Vec<LinkItem> {
    [
        (
            "debian-13-amd64-netinst.iso",
            "Image d'installation (réseau)",
        ),
        ("debian-13-amd64-DVD-1.iso", "Image DVD 1"),
        ("SHA256SUMS", "Empreintes"),
        ("SHA256SUMS.sign", "Signature des empreintes"),
        ("notes-de-version.pdf", "Notes de version"),
        ("guide-installation.epub", "Guide d'installation"),
        ("firmware.zip", "Micrologiciels"),
        ("logo-debian.svg", "Logo"),
        ("presentation.mp4", "Présentation vidéo"),
        ("README.txt", "Lisez-moi"),
    ]
    .into_iter()
    .map(|(file, text)| LinkItem {
        url: format!("https://miroir.exemple.org/pub/debian/{file}"),
        text: Some(text.to_owned()),
    })
    .collect()
}

#[cfg(test)]
mod tests;
