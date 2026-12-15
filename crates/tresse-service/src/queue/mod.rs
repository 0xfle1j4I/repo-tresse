//! File d'attente réelle (phase 3) : l'acteur du service qui pilote le moteur et la base d'état,
//! derrière la même API que la simulation (ADR-0005, ADR-0013).
//!
//! Invariants :
//! - l'acteur possède seul la liste ; chaque transfert tourne dans sa tâche et ne parle à l'acteur
//!   que par messages (progression, fin) ;
//! - un téléchargement n'a jamais deux transferts à la fois : un nouveau ne part qu'une fois la
//!   tâche du précédent terminée ;
//! - aucune boucle d'interrogation : les reprises attendent leur échéance (`sleep_until`), la
//!   progression n'est diffusée (10 par seconde) que pendant un transfert ;
//! - la base suit chaque changement d'état ; la progression y est regroupée (une écriture par
//!   seconde au plus) ;
//! - un fichier n'est jamais écrasé ni supprimé s'il n'a pas été créé par Tresse.

mod commands;
mod convert;
mod entry;
mod files;
mod import;
mod media;
#[cfg(test)]
mod media_tests;
mod runner;
mod schedule;
#[cfg(test)]
mod tests;
mod transfers;
mod updates;
#[cfg(test)]
mod updates_tests;

pub use updates::release_page;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{broadcast, mpsc};
use tokio::time::{Instant, MissedTickBehavior};
use tresse_api::{
    API_VERSION, ApiError, AppInfo, BackendEvent, BackendMode, BrowserStatus, ErrorCode, IdRequest,
    ImportSummary, Platform,
};
use tresse_core::{
    ByteCount, DownloadEvent, DownloadId, DownloadState, Machine, SaveDir, Settings, SpeedLimit,
};
use tresse_engine::{ClientConfig, Engine, EngineError, EngineOptions, Finished, Update};
use tresse_media::info::Analysis;
use tresse_media::install::InstallProgress;
use tresse_media::ytdlp::MediaFailure;
use tresse_store::{OpenReport, Store, StoreError, StoreHandle};

use crate::handle::{Command, Reply, ServiceHandle, Subscription};
use entry::Entry;
use media::{InstallFailure, MediaState, MediaUpdate};
use runner::{MediaSetup, Real, Runner};

/// Capacité de la boîte aux lettres de l'acteur.
const COMMAND_CAPACITY: usize = 256;
/// Capacité du canal d'événements ; un abonné trop lent reçoit `Lagged` et se resynchronise.
const EVENT_CAPACITY: usize = 1024;
/// Rythme de la progression diffusée.
const TICK: Duration = Duration::from_millis(100);
/// Temps laissé aux transferts pour s'arrêter à la fermeture (NEW-23 : moins de 5 secondes).
const SHUTDOWN_BUDGET: Duration = Duration::from_millis(4500);

/// Réglages du service réel.
#[derive(Debug, Clone)]
pub struct Config {
    /// Fichier de la base d'état.
    pub database: PathBuf,
    /// Dossier Téléchargements de l'utilisateur : le dossier principal par défaut est
    /// `<ce dossier>/Tresse`.
    pub user_downloads: PathBuf,
    /// Dossier des outils vidéo (yt-dlp, Deno, ffmpeg) ; aucun : vidéos refusées (ligne de
    /// commande).
    pub tools: Option<PathBuf>,
    /// Dossier de données d'IDM-REA (`%LOCALAPPDATA%\DownloadManager`) : repris au premier
    /// démarrage s'il existe ; aucun : rien à reprendre (Linux, ligne de commande).
    pub idm_rea: Option<PathBuf>,
    /// Dossier de travail des téléchargements (ADR-0017) : fichiers partiels et fichiers de
    /// travail de yt-dlp, le fichier terminé seul rejoint sa destination ; aucun : à côté de la
    /// destination (ligne de commande).
    pub temp: Option<PathBuf>,
}

/// Compte rendu du démarrage (à journaliser ; rien n'y est supprimé).
#[derive(Debug)]
pub struct StartReport {
    /// Base neuve, ou abîmée et mise de côté.
    pub database: OpenReport,
    /// Lignes illisibles ignorées.
    pub skipped: usize,
    /// Lignes réparées (reprise depuis le début).
    pub repaired: usize,
    /// Réglages illisibles ou inutilisables ici, remplacés par leur valeur par défaut.
    pub corrected_settings: Vec<&'static str>,
    /// Téléchargements dont le fichier partiel a disparu : ils repartiront du début.
    pub missing_partials: usize,
    /// Fichiers partiels qu'aucun téléchargement n'utilise (jamais supprimés automatiquement).
    pub orphan_partials: Vec<PathBuf>,
    /// Données d'IDM-REA reprises (premier démarrage).
    pub imported: Option<ImportSummary>,
}

/// Démarrage impossible.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// Dossier Téléchargements inutilisable (chemin relatif, trop long...).
    #[error("dossier de téléchargement inutilisable")]
    Downloads,
    /// Base d'état.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Moteur (proxy du système illisible...).
    #[error(transparent)]
    Engine(#[from] EngineError),
}

/// Démarre le service réel : renvoie la poignée, la tâche de l'acteur (à lancer par l'appelant
/// sur son exécuteur) et le compte rendu du démarrage. Bloquant (ouverture de la base) : à
/// appeler hors d'une tâche asynchrone.
pub fn start(
    config: &Config,
) -> Result<
    (
        ServiceHandle,
        impl Future<Output = ()> + Send + 'static,
        StartReport,
    ),
    StartError,
> {
    let engine = Engine::new(
        &ClientConfig::default(),
        SpeedLimit::Unlimited,
        EngineOptions::default(),
    )?;
    let media = config.tools.clone().and_then(MediaSetup::new);
    let started = start_with(config, Real::new(engine, media))?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "service démarré");
    Ok(started)
}

/// Démarre avec un exécuteur donné (le moteur, ou un faux dans les tests).
fn start_with<R: Runner>(
    config: &Config,
    runner: R,
) -> Result<
    (
        ServiceHandle,
        impl Future<Output = ()> + Send + 'static,
        StartReport,
    ),
    StartError,
> {
    let user_downloads = SaveDir::new(&config.user_downloads).map_err(|_| StartError::Downloads)?;
    let (store, opened) = Store::open(&config.database)?;
    let imported = import::first_start(config.idm_rea.as_deref(), &opened.report);
    let summary = imported.as_ref().map(import::summary);
    let (imported_settings, imported_downloads) = imported
        .map(|import| (import.settings, import.downloads))
        .unwrap_or_default();
    let folder_exists = |path: &Path| path.is_dir();
    let normalized = Settings::normalize(
        imported_settings.as_ref().unwrap_or(&opened.settings.raw),
        &Machine {
            user_downloads: &user_downloads,
            folder_exists: &folder_exists,
        },
    );
    runner.set_limit(normalized.settings.speed_limit);
    let mut report = StartReport {
        database: opened.report,
        skipped: opened.downloads.skipped.len(),
        repaired: opened.downloads.repaired.len(),
        corrected_settings: normalized
            .corrected
            .iter()
            .map(|field| field.contract_name())
            .collect(),
        missing_partials: 0,
        orphan_partials: Vec::new(),
        imported: summary.clone(),
    };
    let entries: Vec<Entry> = opened
        .downloads
        .downloads
        .into_iter()
        .chain(imported_downloads)
        .map(|record| restored(record, &mut report))
        .collect();
    let temp = config.temp.as_ref().and_then(|dir| SaveDir::new(dir).ok());
    report.orphan_partials = orphans(&entries, temp.as_ref());
    let (tx, rx) = mpsc::channel(COMMAND_CAPACITY);
    let (events, _) = broadcast::channel(EVENT_CAPACITY);
    let (internal, internal_rx) = mpsc::unbounded_channel();
    let queue = Queue {
        runner,
        handle: store.handle(),
        store: Some(store),
        events,
        internal,
        entries,
        settings: normalized.settings,
        leaving: HashMap::new(),
        closing: false,
        browser: (false, None),
        media: MediaState::default(),
        scheduled: None,
        updates: updates::Updates::default(),
        unsaved_import: summary.is_some(),
        import: summary,
        temp,
    };
    Ok((ServiceHandle::new(tx), queue.run(rx, internal_rx), report))
}

/// Téléchargement relu au démarrage : rien ne repart tout seul (un transfert interrompu est mis
/// en pause, une capture dont la fenêtre a disparu est gardée en pause, comme "Plus tard").
fn restored(mut record: tresse_store::StoredDownload, report: &mut StartReport) -> Entry {
    record.state = match record.state.after_restart() {
        DownloadState::PendingConfirmation => DownloadState::Paused,
        state => state,
    };
    let lost = record.state != DownloadState::Completed
        && record
            .partial_file
            .as_deref()
            .is_some_and(|partial| !partial.is_file());
    if lost {
        // Fichier partiel disparu : la progression enregistrée ne correspond plus à rien.
        report.missing_partials += 1;
        record.plan = None;
        record.downloaded_without_plan = ByteCount::ZERO;
        record.partial_file = None;
        record.validators = tresse_store::Validators::default();
    }
    Entry::new(record)
}

/// Fichiers `.part` des dossiers connus qu'aucun téléchargement n'utilise (ceux de yt-dlp pour
/// une vidéo de la liste sont à elle).
fn orphans(entries: &[Entry], temp: Option<&SaveDir>) -> Vec<PathBuf> {
    let stems: Vec<String> = entries
        .iter()
        .filter_map(|entry| media::work_of(entry, temp))
        .map(|(_, stem)| format!("{stem}."))
        .collect();
    let known: HashSet<PathBuf> = entries
        .iter()
        .filter_map(|entry| entry.record.partial_file.clone())
        .collect();
    let dirs: HashSet<PathBuf> = entries
        .iter()
        .map(|entry| entry.work_dir().as_path().to_path_buf())
        .chain(
            entries
                .iter()
                .map(|entry| entry.record.save_dir.as_path().to_path_buf()),
        )
        .chain(temp.map(|dir| dir.as_path().to_path_buf()))
        .collect();
    files::orphan_partials(&dirs, &known)
        .into_iter()
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            !stems.iter().any(|stem| name.starts_with(stem.as_str()))
        })
        .collect()
}

/// Retiré pendant que son transfert s'arrête : fichiers à supprimer une fois la tâche finie.
#[derive(Debug, Default)]
struct Leaving {
    /// Supprimer aussi un fichier terminé entre-temps (capture annulée, "supprimer le fichier").
    delete_completed: bool,
    /// Fichiers partiels connus.
    partials: Vec<PathBuf>,
    /// Fichiers de travail de yt-dlp : dossier et nom technique (vidéo).
    work: Option<(PathBuf, String)>,
}

/// Message d'une tâche de transfert ou de déplacement vers l'acteur.
#[derive(Debug)]
enum Internal {
    /// Nouvelles d'un transfert.
    Update(DownloadId, Update),
    /// Fin d'un transfert.
    Done(DownloadId, Result<Finished, EngineError>),
    /// Nouvelles d'une vidéo.
    Media(DownloadId, MediaUpdate),
    /// Fin d'une vidéo.
    MediaDone(DownloadId, Result<Finished, MediaFailure>),
    /// Avancement de l'installation des outils.
    ToolsProgress(InstallProgress),
    /// Fin de l'installation des outils.
    ToolsInstalled(Result<(), InstallFailure>),
    /// Fin d'une analyse.
    Analyzed {
        key: media::CacheKey,
        result: Result<Analysis, MediaFailure>,
        reply: Option<Reply<tresse_api::MediaInfo>>,
    },
    /// Réponse de la liste des versions publiées (NEW-29).
    Releases(Result<Vec<u8>, EngineError>),
    /// Fin du déplacement d'un fichier terminé.
    Moved {
        id: DownloadId,
        /// Emplacement d'origine (gardé si le déplacement échoue).
        from: PathBuf,
        result: std::io::Result<(PathBuf, tresse_core::FileName)>,
        /// Demande à laquelle répondre une fois le fichier déplacé (`moveDownload`).
        reply: Option<Reply<tresse_api::DownloadSnapshot>>,
    },
}

/// L'acteur.
struct Queue<R: Runner> {
    runner: R,
    store: Option<Store>,
    handle: StoreHandle,
    events: broadcast::Sender<BackendEvent>,
    internal: mpsc::UnboundedSender<Internal>,
    /// Téléchargements, du plus ancien au plus récent.
    entries: Vec<Entry>,
    settings: Settings,
    leaving: HashMap<DownloadId, Leaving>,
    /// Arrêt en cours : plus aucun transfert ne démarre.
    closing: bool,
    /// Hôte natif déclaré, dernier message du navigateur (millisecondes Unix).
    browser: (bool, Option<u64>),
    /// Vidéos : outils, analyses.
    media: MediaState,
    /// Départ programmé de la file (NEW-28).
    scheduled: Option<jiff::Timestamp>,
    /// Vérification des nouvelles versions (NEW-29).
    updates: updates::Updates,
    /// Données d'IDM-REA reprises à ce démarrage (récapitulatif de `getInfo`).
    import: Option<ImportSummary>,
    /// Reprise d'IDM-REA pas encore enregistrée en base (fait au premier tour de l'acteur).
    unsaved_import: bool,
    /// Dossier de travail des téléchargements (ADR-0017).
    temp: Option<SaveDir>,
}

fn answer<T>(reply: Reply<T>, value: Result<T, ApiError>) {
    // Le demandeur a abandonné (fenêtre fermée) : rien à faire.
    let _ = reply.send(value);
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Erreur de la base, sans détail interne pour l'interface (le détail va aux journaux).
fn store_failed(_error: &StoreError) -> ApiError {
    ApiError::new(
        ErrorCode::Internal,
        "La base d'état de Tresse est inaccessible : réessayez, ou redémarrez l'application.",
    )
}

fn unavailable(message: &str) -> ApiError {
    ApiError::new(ErrorCode::Unavailable, message)
}

fn refused(message: &str) -> ApiError {
    ApiError::new(ErrorCode::InvalidTransition, message)
}

fn info(import: Option<ImportSummary>) -> AppInfo {
    let platform = if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    };
    AppInfo {
        api_version: API_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        platform,
        mode: BackendMode::Real,
        import,
    }
}

impl<R: Runner> Queue<R> {
    /// Enregistre ce qui vient d'IDM-REA : chaque téléchargement, puis les réglages. Une base
    /// indisponible est journalisée : l'état en mémoire reste juste pour cette session.
    async fn save_import(&mut self) {
        let mut saved = 0_usize;
        for index in 0..self.entries.len() {
            if self.save(index).await.is_ok() {
                saved += 1;
            }
        }
        if let Err(error) = self.handle.save_settings(self.settings.clone()).await {
            tracing::warn!(erreur = %error, "réglages d'IDM-REA non enregistrés");
        }
        tracing::info!(
            telechargements = saved,
            "données d'IDM-REA reprises au premier démarrage"
        );
    }

    async fn run(
        mut self,
        mut commands: mpsc::Receiver<Command>,
        mut internal: mpsc::UnboundedReceiver<Internal>,
    ) {
        if std::mem::take(&mut self.unsaved_import) {
            self.save_import().await;
        }
        self.load_schedule().await;
        self.load_updates().await;
        let mut ticker = tokio::time::interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            let next_retry = self.next_retry();
            let next_schedule = self
                .scheduled
                .map(|at| schedule::wake_at(at, jiff::Timestamp::now()));
            let next_update = self.updates.due();
            let transferring = self.entries.iter().any(Entry::is_transferring);
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Shutdown(reply)) => {
                        self.shutdown(&mut internal).await;
                        tracing::info!("service arrêté");
                        answer(reply, Ok(()));
                        return;
                    }
                    Some(command) => self.handle(command).await,
                    None => break,
                },
                Some(message) = internal.recv() => self.on_internal(message).await,
                () = sleep_until(next_retry), if next_retry.is_some() => self.on_retry_due(),
                () = sleep_until(next_schedule), if next_schedule.is_some() => {
                    self.on_schedule_due().await;
                }
                () = sleep_until(next_update), if next_update.is_some() => self.on_update_due(),
                _ = ticker.tick(), if transferring => self.emit_progress(),
            }
        }
        // Plus aucune poignée : arrêt propre quand même.
        self.shutdown(&mut internal).await;
    }

    async fn handle(&mut self, command: Command) {
        match command {
            Command::Info(reply) => answer(reply, Ok(info(self.import.clone()))),
            Command::List(request, reply) => answer(reply, Ok(self.list(&request))),
            Command::Get(IdRequest { id }, reply) => {
                let result = self.find_api(&id).and_then(|index| self.snapshot(index));
                answer(reply, result);
            }
            Command::Add(request, reply) => answer(reply, self.add(request).await),
            Command::Capture(request, reply) => answer(reply, self.capture(request).await),
            Command::AddMedia(request, reply) => answer(reply, self.add_media(request).await),
            Command::Analyze(request, reply) => self.analyze(&request, reply),
            Command::Prepare(url, reply) => {
                self.prepare(&url);
                answer(reply, Ok(()));
            }
            Command::Classify(request, reply) => {
                answer(reply, crate::contract::classify(&request.url));
            }
            Command::Start(IdRequest { id }, reply) => answer(reply, self.start(&id).await),
            Command::Pause(IdRequest { id }, reply) => answer(reply, self.pause(&id).await),
            Command::StartAll(reply) => answer(reply, Ok(self.start_all().await)),
            Command::PauseAll(reply) => answer(reply, Ok(self.pause_all().await)),
            Command::Remove(request, reply) => answer(reply, self.remove(&request).await),
            Command::MissingFiles(reply) => self.missing_files(reply),
            Command::FindByAddress(request, reply) => {
                answer(reply, self.find_by_address(&request));
            }
            Command::FindSameAddress(IdRequest { id }, reply) => {
                answer(reply, self.find_same_address(&id));
            }
            Command::GetSchedule(reply) => answer(reply, Ok(self.schedule())),
            Command::CheckUpdate(request, reply) => self.check_update(&request, reply),
            Command::SetSchedule(request, reply) => {
                answer(reply, self.set_schedule(&request).await);
            }
            Command::Confirm(request, reply) => self.confirm(request, reply).await,
            Command::CancelPending(IdRequest { id }, reply) => {
                answer(reply, self.cancel_pending(&id).await);
            }
            Command::Move(request, reply) => self.move_download(request, reply).await,
            Command::Settings(reply) => {
                answer(reply, Ok(convert::settings_to_api(&self.settings)));
            }
            Command::UpdateSettings(request, reply) => {
                answer(reply, self.update_settings(&request.settings).await);
            }
            Command::ToolsStatus(reply) => answer(reply, Ok(self.tools_status())),
            Command::InstallTools(reply) => self.install_tools(reply),
            Command::BrowserStatus(reply) => answer(
                reply,
                Ok(BrowserStatus {
                    host_registered: self.browser.0,
                    last_contact: self.browser.1.map(convert::stamp),
                }),
            ),
            Command::Simulate(_, reply) => answer(
                reply,
                Err(unavailable("Fonction réservée au mode simulation.")),
            ),
            Command::Subscribe(reply) => answer(reply, Ok(self.subscribe())),
            Command::Announce(event, reply) => {
                self.emit(*event);
                answer(reply, Ok(()));
            }
            Command::Browser(note, reply) => {
                match note {
                    crate::BrowserNote::Registered(registered) => self.browser.0 = registered,
                    crate::BrowserNote::Contact => self.browser.1 = Some(now_millis()),
                }
                answer(reply, Ok(()));
            }
            Command::Clipboard(text, reply) => {
                self.on_clipboard(&text);
                answer(reply, Ok(()));
            }
            // Traité par la boucle, qui s'arrête ensuite.
            Command::Shutdown(reply) => answer(reply, Ok(())),
        }
    }

    /// Lien copié (UI-07) : proposé s'il ressemble à un téléchargement, que la surveillance est
    /// activée et que la même adresse n'est pas déjà en cours.
    fn on_clipboard(&self, text: &str) {
        if !self.settings.monitor_clipboard {
            return;
        }
        let Some(proposal) = crate::clipboard::proposal(text) else {
            return;
        };
        let active = self.entries.iter().any(|entry| {
            entry.record.url == proposal.url
                && (entry.pending
                    || matches!(
                        entry.record.state,
                        DownloadState::Queued
                            | DownloadState::Connecting
                            | DownloadState::Downloading
                            | DownloadState::Retrying(_)
                    ))
        });
        if !active {
            self.emit(proposal.event());
        }
    }

    fn subscribe(&self) -> Subscription {
        Subscription {
            snapshot: self
                .entries
                .iter()
                .filter(|entry| !entry.pending)
                .map(Entry::snapshot)
                .collect(),
            events: self.events.subscribe(),
        }
    }

    fn list(&self, request: &tresse_api::ListRequest) -> tresse_api::ListPage {
        crate::contract::page(
            self.entries
                .iter()
                .rev()
                .filter(|entry| !entry.pending)
                .map(Entry::snapshot),
            request,
        )
    }

    fn emit(&self, event: BackendEvent) {
        // Aucun abonné (aucune fenêtre ouverte) : l'événement n'intéresse personne.
        let _ = self.events.send(event);
    }

    fn snapshot(&self, index: usize) -> Result<tresse_api::DownloadSnapshot, ApiError> {
        self.entries
            .get(index)
            .map(Entry::snapshot)
            .ok_or_else(ApiError::not_found)
    }

    /// Diffuse l'état d'un téléchargement (rien pour une capture en attente, REL-08).
    fn changed(&self, index: usize) {
        if let Some(entry) = self.entries.get(index).filter(|entry| !entry.pending) {
            self.emit(BackendEvent::DownloadChanged {
                download: entry.snapshot(),
            });
        }
    }

    fn find(&self, id: DownloadId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.record.id == id)
    }

    fn find_api(&self, id: &tresse_api::DownloadId) -> Result<usize, ApiError> {
        let id = convert::id_from_api(id)?;
        self.find(id).ok_or_else(ApiError::not_found)
    }

    /// Enregistre l'état complet d'un téléchargement.
    async fn save(&self, index: usize) -> Result<(), ApiError> {
        let Some(entry) = self.entries.get(index) else {
            return Err(ApiError::not_found());
        };
        self.handle
            .save_download(entry.stored())
            .await
            .map_err(|error| store_failed(&error))
    }

    /// Applique un événement de la machine à états (table 3.5) ; refuse une transition absente.
    fn transition(&mut self, index: usize, event: DownloadEvent) -> bool {
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        match entry.record.state.apply(event) {
            Ok(next) => {
                entry.record.state = next;
                true
            }
            Err(_) => false,
        }
    }

    fn next_retry(&self) -> Option<Instant> {
        self.entries
            .iter()
            .filter_map(|entry| entry.retry_due)
            .min()
    }

    fn emit_progress(&self) {
        let items: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.is_transferring() && !entry.moving)
            .map(Entry::tick)
            .collect();
        if !items.is_empty() {
            self.emit(BackendEvent::Progress { items });
        }
    }

    /// Démarre les téléchargements en file, dans l'ordre d'ajout, sans dépasser la limite de
    /// téléchargements simultanés (SVC-01) ; les captures en attente sont hors limite.
    fn fill_queue(&mut self) {
        if self.closing {
            return;
        }
        let limit = usize::from(self.settings.concurrent_downloads.get());
        let mut active = self.entries.iter().filter(|e| e.holds_a_slot()).count();
        for index in 0..self.entries.len() {
            if active >= limit {
                return;
            }
            let ready = self.entries.get(index).is_some_and(|entry| {
                !entry.pending
                    && entry.record.state == DownloadState::Queued
                    && entry.running.is_none()
                    && !entry.moving
            });
            if ready {
                self.begin(index);
                active += 1;
            }
        }
    }

    /// Lance le transfert d'un téléchargement en file (y compris une capture en attente).
    fn begin(&mut self, index: usize) {
        if self.transition(index, DownloadEvent::SlotFree) {
            self.launch(index);
            self.changed(index);
        }
    }
}

async fn sleep_until(due: Option<Instant>) {
    match due {
        Some(due) => tokio::time::sleep_until(due).await,
        None => std::future::pending().await,
    }
}
