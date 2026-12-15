//! API asynchrone du backend : une méthode par opération du contrat.

use tokio::sync::{broadcast, mpsc, oneshot};
use tresse_api::{
    AddMediaRequest, AddRequest, Affected, AnalyzeRequest, ApiError, AppInfo, BackendEvent,
    BrowserStatus, CheckUpdateRequest, ClassifyRequest, ClassifyResult, ConfirmRequest,
    DownloadSnapshot, ErrorCode, FindByAddressRequest, FoundDownloads, IdRequest, ListPage,
    ListRequest, MediaInfo, MissingFiles, MoveRequest, RemoveRequest, Schedule, ScheduleRequest,
    Settings, SimulateRequest, ToolsStatus, UpdateSettingsRequest, UpdateStatus,
};

/// Réponse attendue par le demandeur.
pub(crate) type Reply<T> = oneshot::Sender<Result<T, ApiError>>;

/// Message envoyé à l'acteur du service.
#[derive(Debug)]
pub(crate) enum Command {
    Info(Reply<AppInfo>),
    List(ListRequest, Reply<ListPage>),
    Get(IdRequest, Reply<DownloadSnapshot>),
    Add(AddRequest, Reply<DownloadSnapshot>),
    AddMedia(AddMediaRequest, Reply<DownloadSnapshot>),
    Classify(ClassifyRequest, Reply<ClassifyResult>),
    Analyze(AnalyzeRequest, Reply<MediaInfo>),
    /// Analyse anticipée d'une page vidéo (navigateur) ; répond tout de suite.
    Prepare(String, Reply<()>),
    Start(IdRequest, Reply<DownloadSnapshot>),
    Pause(IdRequest, Reply<DownloadSnapshot>),
    StartAll(Reply<Affected>),
    PauseAll(Reply<Affected>),
    Remove(RemoveRequest, Reply<()>),
    MissingFiles(Reply<MissingFiles>),
    FindByAddress(FindByAddressRequest, Reply<FoundDownloads>),
    FindSameAddress(IdRequest, Reply<FoundDownloads>),
    GetSchedule(Reply<Schedule>),
    SetSchedule(ScheduleRequest, Reply<Schedule>),
    CheckUpdate(CheckUpdateRequest, Reply<UpdateStatus>),
    Confirm(ConfirmRequest, Reply<DownloadSnapshot>),
    CancelPending(IdRequest, Reply<()>),
    Move(MoveRequest, Reply<DownloadSnapshot>),
    Settings(Reply<Settings>),
    UpdateSettings(UpdateSettingsRequest, Reply<Settings>),
    ToolsStatus(Reply<ToolsStatus>),
    InstallTools(Reply<()>),
    BrowserStatus(Reply<BrowserStatus>),
    Simulate(SimulateRequest, Reply<()>),
    Subscribe(Reply<Subscription>),
    Capture(CaptureRequest, Reply<DownloadSnapshot>),
    Announce(Box<BackendEvent>, Reply<()>),
    Browser(BrowserNote, Reply<()>),
    Clipboard(String, Reply<()>),
    Shutdown(Reply<()>),
}

/// État de la liaison avec le navigateur, affiché par `getBrowserStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserNote {
    /// L'hôte natif a été déclaré aux navigateurs (ou ne l'a pas pu).
    Registered(bool),
    /// Un message du navigateur vient d'arriver.
    Contact,
}

/// Fichier confié par le navigateur (phase 4 : hôte natif et extension). Il attend la confirmation
/// de l'utilisateur hors de la liste (REL-08) ; le transfert commence tout de suite si le réglage
/// "Commencer avant la confirmation" est actif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// Adresse du fichier.
    pub url: String,
    /// Page d'origine (`Referer`).
    pub page_url: Option<String>,
    /// Titre de la page d'origine.
    pub page_title: Option<String>,
    /// Nom proposé par le navigateur.
    pub file_name: Option<String>,
    /// Cookies du site visé : gardés en mémoire seulement, jamais écrits sur le disque (NEW-01).
    pub cookie: Option<String>,
    /// Agent utilisateur du navigateur (BRW-05).
    pub user_agent: Option<String>,
}

/// Abonnement : la liste au moment de l'abonnement, puis tous les événements suivants, sans trou
/// ni doublon entre les deux (les deux sont produits par l'acteur dans le même message).
#[derive(Debug)]
pub struct Subscription {
    /// Téléchargements de la liste (hors captures en attente de confirmation).
    pub snapshot: Vec<DownloadSnapshot>,
    /// Événements à partir de l'abonnement.
    pub events: broadcast::Receiver<BackendEvent>,
}

/// Poignée vers le service ; se clone à volonté. Le service s'arrête quand la dernière poignée
/// disparaît.
#[derive(Debug, Clone)]
pub struct ServiceHandle {
    tx: mpsc::Sender<Command>,
}

fn stopped() -> ApiError {
    ApiError::new(
        ErrorCode::Unavailable,
        "Le service de téléchargement s'est arrêté.",
    )
}

impl ServiceHandle {
    pub(crate) fn new(tx: mpsc::Sender<Command>) -> Self {
        Self { tx }
    }

    async fn call<T>(&self, make: impl FnOnce(Reply<T>) -> Command) -> Result<T, ApiError> {
        let (reply, answer) = oneshot::channel();
        self.tx.send(make(reply)).await.map_err(|_| stopped())?;
        answer.await.map_err(|_| stopped())?
    }

    /// `getInfo`
    pub async fn info(&self) -> Result<AppInfo, ApiError> {
        self.call(Command::Info).await
    }

    /// `listDownloads`
    pub async fn list(&self, request: ListRequest) -> Result<ListPage, ApiError> {
        self.call(|r| Command::List(request, r)).await
    }

    /// `getDownload`
    pub async fn get(&self, request: IdRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Get(request, r)).await
    }

    /// `addDownload`
    pub async fn add(&self, request: AddRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Add(request, r)).await
    }

    /// `addMediaDownload`
    pub async fn add_media(&self, request: AddMediaRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::AddMedia(request, r)).await
    }

    /// `classifyLink`
    pub async fn classify(&self, request: ClassifyRequest) -> Result<ClassifyResult, ApiError> {
        self.call(|r| Command::Classify(request, r)).await
    }

    /// `analyzeMedia`
    pub async fn analyze(&self, request: AnalyzeRequest) -> Result<MediaInfo, ApiError> {
        self.call(|r| Command::Analyze(request, r)).await
    }

    /// Analyse anticipée d'une page vidéo (NEW-09) : lancée en arrière-plan si c'est utile et
    /// possible, sans cookies ; le résultat attend dans le cache. Répond sans attendre l'analyse.
    pub async fn prepare(&self, url: String) -> Result<(), ApiError> {
        self.call(|r| Command::Prepare(url, r)).await
    }

    /// `startDownload`
    pub async fn start(&self, request: IdRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Start(request, r)).await
    }

    /// `pauseDownload`
    pub async fn pause(&self, request: IdRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Pause(request, r)).await
    }

    /// `startAll`
    pub async fn start_all(&self) -> Result<Affected, ApiError> {
        self.call(Command::StartAll).await
    }

    /// `pauseAll`
    pub async fn pause_all(&self) -> Result<Affected, ApiError> {
        self.call(Command::PauseAll).await
    }

    /// `removeDownload`
    pub async fn remove(&self, request: RemoveRequest) -> Result<(), ApiError> {
        self.call(|r| Command::Remove(request, r)).await
    }

    /// `listMissingFiles` (NEW-25)
    pub async fn missing_files(&self) -> Result<MissingFiles, ApiError> {
        self.call(Command::MissingFiles).await
    }

    /// `findByAddress` (NEW-27)
    pub async fn find_by_address(
        &self,
        request: FindByAddressRequest,
    ) -> Result<FoundDownloads, ApiError> {
        self.call(|r| Command::FindByAddress(request, r)).await
    }

    /// `getSchedule` (NEW-28)
    pub async fn schedule(&self) -> Result<Schedule, ApiError> {
        self.call(Command::GetSchedule).await
    }

    /// `setSchedule` (NEW-28)
    pub async fn set_schedule(&self, request: ScheduleRequest) -> Result<Schedule, ApiError> {
        self.call(|r| Command::SetSchedule(request, r)).await
    }

    /// `checkUpdate` (NEW-29)
    pub async fn check_update(
        &self,
        request: CheckUpdateRequest,
    ) -> Result<UpdateStatus, ApiError> {
        self.call(|r| Command::CheckUpdate(request, r)).await
    }

    /// `findSameAddress` (NEW-27)
    pub async fn find_same_address(&self, request: IdRequest) -> Result<FoundDownloads, ApiError> {
        self.call(|r| Command::FindSameAddress(request, r)).await
    }

    /// `confirmDownload`
    pub async fn confirm(&self, request: ConfirmRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Confirm(request, r)).await
    }

    /// `cancelPending`
    pub async fn cancel_pending(&self, request: IdRequest) -> Result<(), ApiError> {
        self.call(|r| Command::CancelPending(request, r)).await
    }

    /// `moveDownload`
    pub async fn move_download(&self, request: MoveRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Move(request, r)).await
    }

    /// `getSettings`
    pub async fn settings(&self) -> Result<Settings, ApiError> {
        self.call(Command::Settings).await
    }

    /// `updateSettings`
    pub async fn update_settings(
        &self,
        request: UpdateSettingsRequest,
    ) -> Result<Settings, ApiError> {
        self.call(|r| Command::UpdateSettings(request, r)).await
    }

    /// `getToolsStatus`
    pub async fn tools_status(&self) -> Result<ToolsStatus, ApiError> {
        self.call(Command::ToolsStatus).await
    }

    /// `installTools`
    pub async fn install_tools(&self) -> Result<(), ApiError> {
        self.call(Command::InstallTools).await
    }

    /// `getBrowserStatus`
    pub async fn browser_status(&self) -> Result<BrowserStatus, ApiError> {
        self.call(Command::BrowserStatus).await
    }

    /// `simulateBrowserRequest` (mode simulation seulement).
    pub async fn simulate(&self, request: SimulateRequest) -> Result<(), ApiError> {
        self.call(|r| Command::Simulate(request, r)).await
    }

    /// `subscribe` : liste courante puis événements.
    pub async fn subscribe(&self) -> Result<Subscription, ApiError> {
        self.call(Command::Subscribe).await
    }

    /// Fichier confié par le navigateur : événement `captureRequested`, puis confirmation ou
    /// annulation par la fenêtre de capture.
    pub async fn capture(&self, request: CaptureRequest) -> Result<DownloadSnapshot, ApiError> {
        self.call(|r| Command::Capture(request, r)).await
    }

    /// Demande venue du navigateur ou d'une seconde instance, à montrer par l'interface sans rien
    /// changer à la liste : fenêtre vidéo (`mediaRequested`), fenêtre Liens (`linksRequested`),
    /// fenêtre principale (`activateRequested`). Tout autre événement est refusé.
    pub async fn announce(&self, event: BackendEvent) -> Result<(), ApiError> {
        if !matches!(
            event,
            BackendEvent::MediaRequested { .. }
                | BackendEvent::LinksRequested { .. }
                | BackendEvent::ActivateRequested
        ) {
            return Err(ApiError::new(
                ErrorCode::InvalidTransition,
                "Seules les demandes du navigateur peuvent être annoncées.",
            ));
        }
        self.call(|r| Command::Announce(Box::new(event), r)).await
    }

    /// Texte copié dans le presse-papiers (UI-07) : proposé à l'interface (`clipboardLink`) s'il
    /// ressemble à un téléchargement et que la surveillance est activée. Jamais journalisé ni gardé.
    pub async fn clipboard_text(&self, text: String) -> Result<(), ApiError> {
        self.call(|r| Command::Clipboard(text, r)).await
    }

    /// Note l'état de la liaison avec le navigateur (déclaration de l'hôte, dernier contact).
    pub async fn note_browser(&self, note: BrowserNote) -> Result<(), ApiError> {
        self.call(|r| Command::Browser(note, r)).await
    }

    /// Arrêt propre (NEW-23) : transferts arrêtés, progression enregistrée, base fermée ; répond
    /// quand tout est fait (5 secondes au plus). Le service ne répond plus ensuite.
    pub async fn shutdown(&self) -> Result<(), ApiError> {
        self.call(Command::Shutdown).await
    }
}
