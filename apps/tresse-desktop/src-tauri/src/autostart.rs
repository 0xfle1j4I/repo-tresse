//! Démarrage avec le système (T7.4) : l'entrée de session suit le réglage `startWithSystem`
//! (mode réel seulement : la simulation ne touche jamais au système). Au démarrage, l'entrée est
//! réécrite avec le chemin actuel du programme (déplacé ou mis à jour entre-temps).

use tokio::sync::broadcast::error::RecvError;
use tresse_api::BackendEvent;
use tresse_service::ServiceHandle;

/// Applique le réglage maintenant, puis à chaque changement.
pub fn follow(service: &ServiceHandle) {
    let service = service.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(program) = std::env::current_exe() else {
            return;
        };
        let apply = |enabled: bool| {
            let program = program.clone();
            // Fichier ou registre : hors des fils de l'exécuteur. Un échec (chemin du programme
            // inutilisable, dossier en lecture seule) laisse l'entrée telle quelle et se signale.
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(error) = tresse_sys::autostart::apply(enabled, &program) {
                    crate::warn(&format!(
                        "Tresse : démarrage avec le système non appliqué ({error})."
                    ));
                }
            });
        };
        let mut current = match service.settings().await {
            Ok(settings) => {
                apply(settings.start_with_system);
                settings.start_with_system
            }
            Err(_) => return,
        };
        let Ok(mut subscription) = service.subscribe().await else {
            return;
        };
        loop {
            match subscription.events.recv().await {
                Ok(BackendEvent::SettingsChanged { settings })
                    if settings.start_with_system != current =>
                {
                    current = settings.start_with_system;
                    apply(current);
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}
