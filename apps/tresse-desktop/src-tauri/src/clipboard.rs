//! Surveillance du presse-papiers (UI-07) : chaque texte copié part au service, qui ne propose que
//! les liens de téléchargement (`clipboardLink`) puis l'oublie. La surveillance suit le réglage
//! `monitorClipboard` ; elle démarre suspendue tant que le réglage n'est pas lu.

use std::sync::Arc;

use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tresse_api::BackendEvent;
use tresse_service::ServiceHandle;
use tresse_sys::clipboard::Watcher;

/// Textes copiés en attente au plus : au-delà (rafale de copies), le texte est ignoré.
const QUEUE: usize = 8;

/// Lance la surveillance ; la valeur rendue doit rester vivante (état de l'application).
pub fn start(service: &ServiceHandle) -> Arc<Watcher> {
    let (texts, mut received) = mpsc::channel::<String>(QUEUE);
    let watcher = Arc::new(Watcher::start(false, move |text| {
        let _ = texts.try_send(text);
    }));
    let relay = service.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(text) = received.recv().await {
            let _ = relay.clipboard_text(text).await;
        }
    });
    let follower = Arc::clone(&watcher);
    let service = service.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(settings) = service.settings().await {
            follower.set_enabled(settings.monitor_clipboard);
        }
        let Ok(mut subscription) = service.subscribe().await else {
            return;
        };
        loop {
            match subscription.events.recv().await {
                Ok(BackendEvent::SettingsChanged { settings }) => {
                    follower.set_enabled(settings.monitor_clipboard);
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
    watcher
}
