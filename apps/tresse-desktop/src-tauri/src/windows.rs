//! Fenêtres secondaires : création depuis Rust uniquement (aucune fenêtre ne peut en créer une
//! depuis la `WebView`), et coordination avec les événements du service (capture, fin, échec...).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::oneshot;
use tresse_api::{
    ApiError, BackendEvent, ConfirmRequest, DownloadId, DownloadStatus, ErrorCode, IdRequest,
    WindowKind, WindowPayload,
};
use tresse_service::ServiceHandle;

/// Données en attente pour les fenêtres vidéo et liens, par étiquette de fenêtre.
#[derive(Debug, Default)]
pub struct Payloads(Mutex<HashMap<String, WindowPayload>>);

impl Payloads {
    /// Remet les données de la fenêtre, une seule fois.
    pub fn take(&self, label: &str) -> Option<WindowPayload> {
        self.0.lock().ok()?.remove(label)
    }

    fn put(&self, label: String, payload: WindowPayload) {
        if let Ok(mut map) = self.0.lock() {
            map.insert(label, payload);
        }
    }
}

static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);

fn window_error() -> ApiError {
    ApiError::new(ErrorCode::Internal, "Impossible d'ouvrir la fenêtre.")
}

/// Identifiant sûr dans une étiquette et un chemin : UUID (hexadécimal et tirets) seulement.
fn checked_id(id: Option<&DownloadId>) -> Result<&str, ApiError> {
    let id = id.map(|id| id.0.as_str()).unwrap_or_default();
    let valid =
        !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if valid {
        Ok(id)
    } else {
        Err(ApiError::invalid("id", "Téléchargement non précisé."))
    }
}

struct Spec {
    label: String,
    path: String,
    title: String,
    size: (f64, f64),
}

fn spec(kind: WindowKind, id: Option<&DownloadId>) -> Result<Spec, ApiError> {
    let with_id = |prefix: &str, title: &str, size| -> Result<Spec, ApiError> {
        let id = checked_id(id)?;
        Ok(Spec {
            label: format!("{prefix}-{id}"),
            path: format!("{prefix}/{id}"),
            title: title.to_owned(),
            size,
        })
    };
    match kind {
        WindowKind::Ajouter => Ok(Spec {
            label: "ajouter".to_owned(),
            path: "ajouter".to_owned(),
            title: "Ajouter des téléchargements".to_owned(),
            size: (600.0, 520.0),
        }),
        WindowKind::Reglages => Ok(Spec {
            label: "reglages".to_owned(),
            path: "reglages".to_owned(),
            // UI-10 : la version figure dans le titre des réglages.
            title: format!("Réglages - Tresse {}", env!("CARGO_PKG_VERSION")),
            size: (760.0, 560.0),
        }),
        WindowKind::Apropos => Ok(Spec {
            label: "apropos".to_owned(),
            path: "apropos".to_owned(),
            title: "À propos de Tresse".to_owned(),
            size: (520.0, 560.0),
        }),
        WindowKind::Suivi => with_id("suivi", "Suivi du téléchargement", (620.0, 520.0)),
        WindowKind::Termine => with_id("termine", "Téléchargement terminé", (520.0, 300.0)),
        WindowKind::Echec => with_id("echec", "Échec du téléchargement", (560.0, 440.0)),
        WindowKind::Capture => with_id("capture", "Téléchargement détecté", (560.0, 440.0)),
    }
}

/// Longueur maximale d'une adresse remise à la fenêtre Ajouter (comme `HttpUrl`).
const MAX_URL_LEN: usize = 32 * 1024;

/// Ouvre la fenêtre Ajouter, préremplie avec `url` (lien copié, UI-07) ; déjà ouverte, elle lit
/// l'adresse en reprenant le focus.
pub fn open_ajouter(app: &AppHandle, url: Option<String>) -> Result<(), ApiError> {
    if let Some(url) = url {
        let lower = url.to_ascii_lowercase();
        let valid = url.len() <= MAX_URL_LEN
            && (lower.starts_with("https://") || lower.starts_with("http://"))
            && !url.chars().any(|c| c.is_control() || c.is_whitespace());
        if !valid {
            return Err(ApiError::invalid("url", "Cette adresse n'est pas valide."));
        }
        app.state::<Payloads>().put(
            "ajouter".to_owned(),
            WindowPayload::Ajouter { urls: vec![url] },
        );
    }
    open(app, WindowKind::Ajouter, None)
}

/// Ouvre (ou ramène au premier plan) une fenêtre de l'interface.
pub fn open(app: &AppHandle, kind: WindowKind, id: Option<&DownloadId>) -> Result<(), ApiError> {
    let spec = spec(kind, id)?;
    show(app, &spec)
}

fn show(app: &AppHandle, spec: &Spec) -> Result<(), ApiError> {
    if let Some(window) = app.get_webview_window(&spec.label) {
        let _ = window.unminimize();
        return window.set_focus().map_err(|_| window_error());
    }
    let builder = WebviewWindowBuilder::new(app, &spec.label, WebviewUrl::App(spec.path.clone().into()))
            .title(&spec.title)
            .inner_size(spec.size.0, spec.size.1)
            .min_inner_size(spec.size.0.min(480.0), spec.size.1.min(280.0))
            // Linux : taille fixe, comme une boîte de dialogue. Les gestionnaires en mosaïque
            // (Hyprland, Sway) la font alors flotter au centre de l'écran au lieu de la ranger à
            // côté de la fenêtre en cours ; les autres bureaux la centrent aussi.
            .resizable(!cfg!(target_os = "linux"))
            .center();
    // Windows refuse le premier plan à une application qui n'est pas active : la fenêtre de
    // capture s'ouvrait derrière le navigateur, celle de fin derrière la fenêtre principale
    // (recette Windows 10, 0.1.0). Créée au-dessus des autres puis libérée, elle reste devant
    // sans rester épinglée.
    #[cfg(windows)]
    let builder = builder.always_on_top(true);
    let window = builder.build().map_err(|_| window_error())?;
    #[cfg(windows)]
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        // Fenêtre déjà fermée : rien à libérer.
        let _ = window.set_always_on_top(false);
    });
    #[cfg(not(windows))]
    drop(window);
    Ok(())
}

/// Fenêtre vidéo ou liens : données déposées puis fenêtre ouverte.
fn open_with_payload(
    app: &AppHandle,
    prefix: &str,
    title: &'static str,
    payload: WindowPayload,
) -> Result<(), ApiError> {
    let label = format!("{prefix}-{}", NEXT_WINDOW.fetch_add(1, Ordering::Relaxed));
    app.state::<Payloads>().put(label.clone(), payload);
    let size = if prefix == "video" {
        (680.0, 600.0)
    } else {
        (640.0, 560.0)
    };
    show(
        app,
        &Spec {
            label: label.clone(),
            path: prefix.to_owned(),
            title: title.to_owned(),
            size,
        },
    )
}

/// Signal émis quand la fenêtre est détruite (fin du relais d'événements).
pub fn closed_signal(window: &WebviewWindow) -> oneshot::Receiver<()> {
    let (tx, rx) = oneshot::channel();
    let tx = Mutex::new(Some(tx));
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed)
            && let Some(sender) = tx.lock().ok().and_then(|mut slot| slot.take())
        {
            // Le relais s'est peut-être déjà arrêté : rien à faire.
            let _ = sender.send(());
        }
    });
    rx
}

/// Réagit aux événements du service qui ouvrent une fenêtre : capture du navigateur, vidéo, liens,
/// fin ou échec d'un téléchargement suivi, seconde instance.
pub fn spawn_coordinator(app: AppHandle, service: ServiceHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(mut subscription) = service.subscribe().await else {
            return;
        };
        loop {
            match subscription.events.recv().await {
                Ok(event) => react(&app, &service, event).await,
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

async fn react(app: &AppHandle, service: &ServiceHandle, event: BackendEvent) {
    // Une fenêtre qui ne s'ouvre pas n'empêche pas les suivantes : l'erreur est sans conséquence.
    let _ = match event {
        BackendEvent::CaptureRequested { download, .. } => {
            open(app, WindowKind::Capture, Some(&download.id))
                .inspect(|()| later_when_closed(app, service, &download.id))
        }
        BackendEvent::MediaRequested {
            url,
            page_title,
            suggested_name,
        } => open_with_payload(
            app,
            "video",
            "Télécharger une vidéo",
            WindowPayload::Media {
                url,
                page_title,
                suggested_name,
            },
        ),
        BackendEvent::LinksRequested { links, page_title } => open_with_payload(
            app,
            "liens",
            "Liens de la page",
            WindowPayload::Links { links, page_title },
        ),
        BackendEvent::DownloadFinished { id } => {
            let wanted = service
                .settings()
                .await
                .is_ok_and(|s| s.show_completed_window);
            replace_progress_window(app, &id, wanted.then_some(WindowKind::Termine))
        }
        BackendEvent::DownloadFailed { id, .. } => {
            let wanted = service
                .settings()
                .await
                .is_ok_and(|s| s.show_failure_window);
            if wanted {
                open(app, WindowKind::Echec, Some(&id))
            } else {
                Ok(())
            }
        }
        // Seconde instance (UI-08) : la fenêtre principale revient, même cachée dans la barre.
        BackendEvent::ActivateRequested => app.get_webview_window("main").map_or(Ok(()), |main| {
            main.show()
                .and_then(|()| main.unminimize())
                .and_then(|()| main.set_focus())
                .map_err(|_| window_error())
        }),
        _ => Ok(()),
    };
}

/// Fenêtre de capture fermée sans choix (croix, Alt+F4) : comme "Plus tard", le téléchargement est
/// confirmé puis mis en pause, sans rien perdre de ce qui est déjà reçu (UI-12). Après Télécharger,
/// Plus tard ou Annuler, il n'est plus en attente : rien à faire.
fn later_when_closed(app: &AppHandle, service: &ServiceHandle, id: &DownloadId) {
    let Some(window) = app.get_webview_window(&format!("capture-{}", id.0)) else {
        return;
    };
    let closed = closed_signal(&window);
    let service = service.clone();
    let id = id.clone();
    tauri::async_runtime::spawn(async move {
        if closed.await.is_err() {
            return;
        }
        let pending = service
            .get(IdRequest { id: id.clone() })
            .await
            .is_ok_and(|download| download.status == DownloadStatus::PendingConfirmation);
        let confirmed = pending
            && service
                .confirm(ConfirmRequest {
                    id: id.clone(),
                    save_dir: None,
                    file_name: None,
                })
                .await
                .is_ok();
        if confirmed {
            // Un refus éventuel (déjà terminé entre-temps) arrive aussi par les événements.
            let _ = service.pause(IdRequest { id }).await;
        }
    });
}

/// Comme IDM : la fenêtre de suivi d'un téléchargement lancé seul devient la fenêtre "Terminé".
fn replace_progress_window(
    app: &AppHandle,
    id: &DownloadId,
    next: Option<WindowKind>,
) -> Result<(), ApiError> {
    let Some(progress) = app.get_webview_window(&format!("suivi-{}", id.0)) else {
        return Ok(());
    };
    let _ = progress.close();
    next.map_or(Ok(()), |kind| open(app, kind, Some(id)))
}
