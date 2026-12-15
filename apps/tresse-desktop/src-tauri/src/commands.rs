//! Commandes Tauri : une par opération du contrat, sans logique métier.
//!
//! Les arguments arrivent déjà typés (désérialisation stricte, champs inconnus refusés) ; les
//! erreurs repartent en [`ApiError`], sans détail interne.
#![expect(
    clippy::needless_pass_by_value,
    reason = "#[tauri::command] impose de recevoir State, WebviewWindow et les requêtes par valeur"
)]

use std::path::{Path, PathBuf};

use tauri::ipc::Channel;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::broadcast::error::RecvError;
use tresse_api::{
    AddMediaRequest, AddRequest, Affected, AnalyzeRequest, ApiError, AppInfo, BackendEvent,
    BackendMode, BrowserStatus, CheckUpdateRequest, ClassifyRequest, ClassifyResult,
    ConfirmRequest, DownloadSnapshot, ErrorCode, FindByAddressRequest, FoundDownloads, IdRequest,
    ListPage, ListRequest, MediaInfo, MissingFiles, MoveRequest, OpenConfirmation, OpenFileRequest,
    OpenFolderRequest, OpenWindowRequest, RemoveRequest, Schedule, ScheduleRequest, Settings,
    SimulateRequest, ToolsStatus, UpdateSettingsRequest, UpdateStatus, WindowKind, WindowPayload,
};
use tresse_service::ServiceHandle;

use crate::windows::{self, Payloads};

type Answer<T> = Result<T, ApiError>;

#[tauri::command]
pub async fn get_info(service: State<'_, ServiceHandle>) -> Answer<AppInfo> {
    service.info().await
}

#[tauri::command]
pub async fn list_downloads(
    service: State<'_, ServiceHandle>,
    request: ListRequest,
) -> Answer<ListPage> {
    service.list(request).await
}

#[tauri::command]
pub async fn get_download(
    service: State<'_, ServiceHandle>,
    request: IdRequest,
) -> Answer<DownloadSnapshot> {
    service.get(request).await
}

#[tauri::command]
pub async fn add_download(
    service: State<'_, ServiceHandle>,
    request: AddRequest,
) -> Answer<DownloadSnapshot> {
    service.add(request).await
}

#[tauri::command]
pub async fn add_media_download(
    service: State<'_, ServiceHandle>,
    request: AddMediaRequest,
) -> Answer<DownloadSnapshot> {
    service.add_media(request).await
}

#[tauri::command]
pub async fn classify_link(
    service: State<'_, ServiceHandle>,
    request: ClassifyRequest,
) -> Answer<ClassifyResult> {
    service.classify(request).await
}

#[tauri::command]
pub async fn analyze_media(
    service: State<'_, ServiceHandle>,
    request: AnalyzeRequest,
) -> Answer<MediaInfo> {
    service.analyze(request).await
}

#[tauri::command]
pub async fn start_download(
    service: State<'_, ServiceHandle>,
    request: IdRequest,
) -> Answer<DownloadSnapshot> {
    service.start(request).await
}

#[tauri::command]
pub async fn pause_download(
    service: State<'_, ServiceHandle>,
    request: IdRequest,
) -> Answer<DownloadSnapshot> {
    service.pause(request).await
}

#[tauri::command]
pub async fn start_all(service: State<'_, ServiceHandle>) -> Answer<Affected> {
    service.start_all().await
}

#[tauri::command]
pub async fn pause_all(service: State<'_, ServiceHandle>) -> Answer<Affected> {
    service.pause_all().await
}

#[tauri::command]
pub async fn remove_download(
    service: State<'_, ServiceHandle>,
    request: RemoveRequest,
) -> Answer<()> {
    service.remove(request).await
}

#[tauri::command]
pub async fn list_missing_files(service: State<'_, ServiceHandle>) -> Answer<MissingFiles> {
    service.missing_files().await
}

#[tauri::command]
pub async fn find_by_address(
    service: State<'_, ServiceHandle>,
    request: FindByAddressRequest,
) -> Answer<FoundDownloads> {
    service.find_by_address(request).await
}

#[tauri::command]
pub async fn find_same_address(
    service: State<'_, ServiceHandle>,
    request: IdRequest,
) -> Answer<FoundDownloads> {
    service.find_same_address(request).await
}

#[tauri::command]
pub async fn get_schedule(service: State<'_, ServiceHandle>) -> Answer<Schedule> {
    service.schedule().await
}

#[tauri::command]
pub async fn set_schedule(
    service: State<'_, ServiceHandle>,
    request: ScheduleRequest,
) -> Answer<Schedule> {
    service.set_schedule(request).await
}

/// `checkUpdate` (NEW-29)
#[tauri::command]
pub async fn check_update(
    service: State<'_, ServiceHandle>,
    request: CheckUpdateRequest,
) -> Answer<UpdateStatus> {
    service.check_update(request).await
}

/// `openUpdatePage` (NEW-29) : page de la version annoncée par le service, reconstruite depuis son
/// numéro ; l'interface ne donne aucune adresse (pas d'ouverture de liens quelconques).
#[tauri::command]
pub async fn open_update_page(app: AppHandle, service: State<'_, ServiceHandle>) -> Answer<()> {
    let status = service
        .check_update(CheckUpdateRequest { now: false })
        .await?;
    let page = status
        .available
        .and_then(|update| tresse_service::queue::release_page(&update.version))
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                "Aucune nouvelle version connue : Tresse est à jour.",
            )
        })?;
    app.opener()
        .open_url(page, None::<&str>)
        .map_err(|_| opener_failed())
}

#[tauri::command]
pub async fn confirm_download(
    service: State<'_, ServiceHandle>,
    request: ConfirmRequest,
) -> Answer<DownloadSnapshot> {
    service.confirm(request).await
}

#[tauri::command]
pub async fn cancel_pending(service: State<'_, ServiceHandle>, request: IdRequest) -> Answer<()> {
    service.cancel_pending(request).await
}

#[tauri::command]
pub async fn move_download(
    service: State<'_, ServiceHandle>,
    request: MoveRequest,
) -> Answer<DownloadSnapshot> {
    service.move_download(request).await
}

#[tauri::command]
pub async fn get_settings(service: State<'_, ServiceHandle>) -> Answer<Settings> {
    service.settings().await
}

#[tauri::command]
pub async fn update_settings(
    service: State<'_, ServiceHandle>,
    request: UpdateSettingsRequest,
) -> Answer<Settings> {
    service.update_settings(request).await
}

#[tauri::command]
pub async fn get_tools_status(service: State<'_, ServiceHandle>) -> Answer<ToolsStatus> {
    service.tools_status().await
}

#[tauri::command]
pub async fn install_tools(service: State<'_, ServiceHandle>) -> Answer<()> {
    service.install_tools().await
}

#[tauri::command]
pub async fn get_browser_status(service: State<'_, ServiceHandle>) -> Answer<BrowserStatus> {
    service.browser_status().await
}

#[tauri::command]
pub async fn simulate_browser_request(
    service: State<'_, ServiceHandle>,
    request: SimulateRequest,
) -> Answer<()> {
    service.simulate(request).await
}

/// Extensions qu'on ne lance jamais sans confirmation explicite (NEW-16).
const EXECUTABLES: &[&str] = &[
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "bat",
    "cmd",
    "com",
    "ps1",
    "vbs",
    "js",
    "jar",
    "scr",
    "lnk",
    "appimage",
    "sh",
    "run",
    "bin",
    "deb",
    "rpm",
    "desktop",
];

fn is_executable(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| EXECUTABLES.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Fichier ou dossier absent du disque.
async fn missing(service: &ServiceHandle) -> ApiError {
    let simulated = service
        .info()
        .await
        .is_ok_and(|info| info.mode == BackendMode::Simulation);
    ApiError::new(
        ErrorCode::Unavailable,
        if simulated {
            "Introuvable : en mode simulation, rien n'est réellement écrit sur le disque."
        } else {
            "Introuvable : le fichier ou son dossier a été déplacé ou supprimé."
        },
    )
}

fn opener_failed() -> ApiError {
    ApiError::new(
        ErrorCode::Internal,
        "Impossible d'ouvrir cet emplacement avec le système.",
    )
}

/// `openFile` : seulement un téléchargement terminé ; un exécutable demande une confirmation.
#[tauri::command]
pub async fn open_file(
    app: AppHandle,
    service: State<'_, ServiceHandle>,
    request: OpenFileRequest,
) -> Answer<()> {
    let snapshot = service.get(IdRequest { id: request.id }).await?;
    let Some(name) = snapshot.file_name.as_deref() else {
        return Err(ApiError::new(
            ErrorCode::InvalidTransition,
            "Ce téléchargement n'a pas encore de fichier.",
        ));
    };
    let path = PathBuf::from(&snapshot.save_dir).join(name);
    if is_executable(&path) && request.confirmation != Some(OpenConfirmation::ExecutableConfirmed) {
        return Err(ApiError::new(
            ErrorCode::ConfirmationRequired,
            "Ce fichier est un programme : confirmez avant de le lancer.",
        ));
    }
    if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Err(missing(&service).await);
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|_| opener_failed())
}

/// `openFolder` : dossier d'un téléchargement (fichier sélectionné), d'une catégorie, ou principal.
#[tauri::command]
pub async fn open_folder(
    app: AppHandle,
    service: State<'_, ServiceHandle>,
    request: OpenFolderRequest,
) -> Answer<()> {
    if let Some(id) = request.id {
        let snapshot = service.get(IdRequest { id }).await?;
        let file = snapshot
            .file_name
            .as_deref()
            .map(|name| PathBuf::from(&snapshot.save_dir).join(name));
        if let Some(file) = file.filter(|f| f.exists()) {
            return app
                .opener()
                .reveal_item_in_dir(file)
                .map_err(|_| opener_failed());
        }
        let dir = PathBuf::from(snapshot.save_dir);
        if !tokio::fs::try_exists(&dir).await.unwrap_or(false) {
            return Err(missing(&service).await);
        }
        return open_directory(&app, dir);
    }
    let settings = service.settings().await?;
    let mut dir = PathBuf::from(settings.default_save_directory);
    if let Some(category) = request.category.filter(|_| settings.sort_by_category) {
        dir.push(tresse_service::rules::category_folder(category));
    }
    let simulated = service
        .info()
        .await
        .is_ok_and(|info| info.mode == BackendMode::Simulation);
    if !simulated {
        // Dossiers de Tresse : créés au premier besoin, même avant le premier téléchargement.
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|_| missing_folder())?;
    } else if !tokio::fs::try_exists(&dir).await.unwrap_or(false) {
        return Err(missing(&service).await);
    }
    open_directory(&app, dir)
}

fn missing_folder() -> ApiError {
    ApiError::new(
        ErrorCode::Unavailable,
        "Impossible de créer ce dossier : vérifiez le dossier principal dans les réglages.",
    )
}

fn open_directory(app: &AppHandle, dir: PathBuf) -> Answer<()> {
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|_| opener_failed())
}

/// `subscribe` : liste complète (`resync`), puis événements, jusqu'à la fermeture de la fenêtre.
#[tauri::command]
pub async fn subscribe(
    window: WebviewWindow,
    service: State<'_, ServiceHandle>,
    channel: Channel<BackendEvent>,
) -> Answer<()> {
    let subscription = service.subscribe().await?;
    let closed = windows::closed_signal(&window);
    let service = service.inner().clone();
    tauri::async_runtime::spawn(forward(service, subscription, channel, closed));
    Ok(())
}

async fn forward(
    service: ServiceHandle,
    mut subscription: tresse_service::Subscription,
    channel: Channel<BackendEvent>,
    mut closed: tokio::sync::oneshot::Receiver<()>,
) {
    if channel
        .send(BackendEvent::Resync {
            downloads: subscription.snapshot,
        })
        .is_err()
    {
        return;
    }
    loop {
        let event = tokio::select! {
            _ = &mut closed => return,
            event = subscription.events.recv() => event,
        };
        let message = match event {
            Ok(event) => event,
            Err(RecvError::Lagged(_)) => {
                // Trop d'événements manqués : la fenêtre repart d'une liste complète.
                match service.subscribe().await {
                    Ok(fresh) => {
                        subscription = fresh;
                        BackendEvent::Resync {
                            downloads: std::mem::take(&mut subscription.snapshot),
                        }
                    }
                    Err(_) => return,
                }
            }
            Err(RecvError::Closed) => return,
        };
        if channel.send(message).is_err() {
            return;
        }
    }
}

/// Asynchrone : sous Windows, créer une fenêtre depuis une commande synchrone bloque `WebView2`
/// (fenêtre blanche ; "Known issues" de `WebviewWindowBuilder::build`, Tauri 2.12).
#[tauri::command]
pub async fn open_window(app: AppHandle, request: OpenWindowRequest) -> Answer<()> {
    if request.kind == WindowKind::Ajouter {
        return windows::open_ajouter(&app, request.url);
    }
    windows::open(&app, request.kind, request.id.as_ref())
}

/// Ferme la fenêtre qui appelle (aucune fenêtre ne peut en fermer une autre).
#[tauri::command]
pub fn close_window(window: WebviewWindow) -> Answer<()> {
    window
        .close()
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Impossible de fermer la fenêtre."))
}

/// Données d'ouverture de la fenêtre qui appelle, remises une seule fois.
#[tauri::command]
pub fn take_window_payload(
    window: WebviewWindow,
    payloads: State<'_, Payloads>,
) -> Option<WindowPayload> {
    payloads.take(window.label())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_executable;

    #[test]
    fn new_16_opening_an_executable_requires_confirmation() {
        for name in [
            "setup.EXE",
            "installe.msi",
            "script.sh",
            "outil.AppImage",
            "a.ps1",
        ] {
            assert!(is_executable(Path::new(name)), "{name}");
        }
        for name in [
            "photo.jpg",
            "rapport.pdf",
            "archive.zip",
            "sans-extension",
            "exe",
        ] {
            assert!(!is_executable(Path::new(name)), "{name}");
        }
    }
}
