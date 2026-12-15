//! Génère le contexte Tauri et une permission `allow-<commande>` par commande de l'application :
//! chaque fenêtre ne reçoit ensuite que les commandes dont elle a besoin (`capabilities/`).

use std::io::Write;

/// Commandes de l'application (même liste que `tauri::generate_handler!` dans `src/main.rs`).
const COMMANDS: &[&str] = &[
    "get_info",
    "list_downloads",
    "get_download",
    "add_download",
    "add_media_download",
    "classify_link",
    "analyze_media",
    "start_download",
    "pause_download",
    "start_all",
    "pause_all",
    "remove_download",
    "list_missing_files",
    "find_by_address",
    "find_same_address",
    "get_schedule",
    "set_schedule",
    "check_update",
    "open_update_page",
    "confirm_download",
    "cancel_pending",
    "move_download",
    "open_file",
    "open_folder",
    "get_settings",
    "update_settings",
    "get_tools_status",
    "install_tools",
    "get_browser_status",
    "list_browsers",
    "setup_extension",
    "simulate_browser_request",
    "subscribe",
    "open_window",
    "close_window",
    "take_window_payload",
];

fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    if let Err(error) = tauri_build::try_build(attributes) {
        // Message lisible par cargo, puis échec de la compilation.
        let _ = writeln!(std::io::stderr(), "tauri-build : {error:#}");
        std::process::exit(1);
    }
}
