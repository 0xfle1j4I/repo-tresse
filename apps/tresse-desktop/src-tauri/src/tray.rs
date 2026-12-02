//! Icône de la zone de notification : ouvrir, tout reprendre, tout mettre en pause, quitter.
//!
//! Sous Linux, il faut un hôte `StatusNotifier` (Waybar, KDE ; une extension sous GNOME).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager};
use tresse_service::ServiceHandle;

/// Installe l'icône et son menu.
pub fn install(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "ouvrir", "Ouvrir Tresse", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "reprendre", "Tout reprendre", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Tout mettre en pause", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quitter", "Quitter Tresse", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &resume, &pause, &separator, &quit])?;
    let mut builder = TrayIconBuilder::with_id("tresse")
        .tooltip("Tresse")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()));
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "ouvrir" => {
            if let Some(main) = app.get_webview_window("main") {
                // Fenêtre déjà visible ou en cours de fermeture : rien de plus à faire.
                let _ = main.unminimize();
                let _ = main.show();
                let _ = main.set_focus();
            }
        }
        "reprendre" | "pause" => {
            let service = app.state::<ServiceHandle>().inner().clone();
            let resume = id == "reprendre";
            tauri::async_runtime::spawn(async move {
                // Le résultat (nombre d'éléments touchés) arrive aussi par les événements.
                let _ = if resume {
                    service.start_all().await
                } else {
                    service.pause_all().await
                };
            });
        }
        "quitter" => app.exit(0),
        _ => {}
    }
}
