//! Application de bureau Tresse.
//!
//! Couche mince entre l'interface (`WebView`) et le service : chaque commande Tauri appelle
//! [`tresse_service::ServiceHandle`] et renvoie les types du contrat (`tresse-api`). Le service est
//! la file d'attente réelle (moteur HTTP, base d'état dans le dossier de données de l'application) ;
//! la simulation la remplace sur demande (`TRESSE_SIMULATION` = `demo`, `vide` ou un nombre
//! d'éléments), sans changer cette couche (ADR-0013). Fermer l'application arrête proprement le
//! service (NEW-23).
//!
//! Sécurité (ADR-0002) : une capacité par fenêtre, uniquement les commandes nécessaires, aucune
//! permission `core:*`, CSP stricte, aucun contenu distant.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod clipboard;
mod commands;
mod navigateurs;
mod tray;
mod windows;

use std::io::Write;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use tauri::Manager;
use tresse_service::ServiceHandle;
use tresse_service::queue;
use tresse_service::simulation::{self, Scenario};

fn main() {
    // Simulation seulement sur demande : par défaut, de vrais téléchargements.
    let simulated = std::env::var("TRESSE_SIMULATION")
        .ok()
        .map(|value| Scenario::from_env_value(Some(&value)));
    if simulated.is_none() && another_instance_answered() {
        return;
    }
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(windows::Payloads::default())
        .setup(move |app| setup(app, simulated))
        .invoke_handler(tauri::generate_handler![
            commands::get_info,
            commands::list_downloads,
            commands::get_download,
            commands::add_download,
            commands::add_media_download,
            commands::classify_link,
            commands::analyze_media,
            commands::start_download,
            commands::pause_download,
            commands::start_all,
            commands::pause_all,
            commands::remove_download,
            commands::list_missing_files,
            commands::find_by_address,
            commands::find_same_address,
            commands::get_schedule,
            commands::set_schedule,
            commands::check_update,
            commands::open_update_page,
            commands::confirm_download,
            commands::cancel_pending,
            commands::move_download,
            commands::open_file,
            commands::open_folder,
            commands::get_settings,
            commands::update_settings,
            commands::get_tools_status,
            commands::install_tools,
            commands::get_browser_status,
            navigateurs::list_browsers,
            navigateurs::setup_extension,
            commands::simulate_browser_request,
            commands::subscribe,
            commands::open_window,
            commands::close_window,
            commands::take_window_payload,
        ])
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|handle, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(service) = handle.try_state::<ServiceHandle>() {
                    // Progression enregistrée, base fermée : 5 secondes au plus (NEW-23).
                    let _ = tauri::async_runtime::block_on(service.inner().shutdown());
                }
                // Dernières lignes écrites avant la sortie du processus.
                if let Some(logs) = handle.try_state::<Logs>() {
                    drop(logs.0.lock().map(|mut guard| guard.take()));
                }
            }
        }),
        Err(error) => {
            // Aucune fenêtre n'a pu s'ouvrir : la sortie d'erreur est le seul canal restant.
            let _ = writeln!(
                std::io::stderr().lock(),
                "Tresse n'a pas pu démarrer : {error}"
            );
            std::process::exit(1);
        }
    }
}

/// Journaux, service (réel ou simulé), fenêtre principale, zone de notification.
fn setup(
    app: &mut tauri::App,
    simulated: Option<Scenario>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Journaux d'abord : le démarrage du service y figure.
    if let Some(guard) = start_logs(app) {
        app.manage(Logs(Mutex::new(Some(guard))));
    }
    let downloads = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let service = match simulated {
        Some(scenario) => {
            let (service, actor) = simulation::start(&simulation::Config {
                scenario,
                seed: 2026,
                download_root: downloads.join("Tresse"),
            });
            tauri::async_runtime::spawn(actor);
            service
        }
        None => start_real(app, downloads)?,
    };
    app.manage(service.clone());
    app.manage(clipboard::start(&service));
    // Lancé par la session (démarrage avec le système) : zone de notification seulement.
    let at_login = std::env::args().any(|arg| arg == tresse_sys::autostart::ARGUMENT);
    if let Some(window) = app.get_webview_window("main")
        && !at_login
    {
        window.show()?;
    }
    windows::spawn_coordinator(app.handle().clone(), service);
    tray::install(app)?;
    #[cfg(unix)]
    quit_on_sigterm(app.handle().clone());
    Ok(())
}

/// SIGTERM (mise à jour par `scripts/installer.sh`, fin de session, arrêt du système) : même
/// fermeture que "Quitter Tresse", progression enregistrée et base fermée (NEW-23), au lieu d'un
/// arrêt net du processus.
#[cfg(unix)]
fn quit_on_sigterm(app: tauri::AppHandle) {
    use tokio::signal::unix::{SignalKind, signal};
    tauri::async_runtime::spawn(async move {
        let Ok(mut terminate) = signal(SignalKind::terminate()) else {
            return;
        };
        if terminate.recv().await.is_some() {
            app.exit(0);
        }
    });
}

/// Écrivain des journaux, vidé à la fermeture (sinon les dernières lignes se perdent).
struct Logs(Mutex<Option<tracing_appender::non_blocking::WorkerGuard>>);

/// Journaux (6.8, NEW-14) : `journaux/` du dossier local de l'application (à côté des données pour
/// une installation portable), un fichier par jour, 7 jours gardés, sans couleurs ;
/// [`tresse_service::LOG_FILTER`] par défaut, `RUST_LOG` pour le développement. Un dossier
/// impossible à créer : pas de journaux, l'application marche quand même.
fn start_logs(app: &tauri::App) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let dir = match tresse_ipc::explicit_data_dir() {
        Some(data) => data.join("journaux"),
        None => app.path().app_local_data_dir().ok()?.join("journaux"),
    };
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("tresse")
        .filename_suffix("log")
        .max_log_files(7)
        .build(&dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(tresse_service::LOG_FILTER));
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(filter)
        .try_init()
        .ok()?;
    Some(guard)
}

/// Service réel : base d'état dans le dossier de données de l'application, dossier principal
/// par défaut dans Téléchargements.
fn start_real(
    app: &tauri::App,
    downloads: PathBuf,
) -> Result<ServiceHandle, Box<dyn std::error::Error>> {
    // Même dossier que celui que l'hôte natif calcule (TRESSE_DATA_DIR, sinon celui de Tauri).
    let data = match tresse_ipc::data_dir() {
        Some(data) => data,
        None => app.path().app_data_dir()?,
    };
    std::fs::create_dir_all(&data)?;
    // Programmes téléchargés (yt-dlp, Deno, ffmpeg) : dossier local, jamais le profil itinérant de
    // Windows ; à côté des données pour une installation portable (repère ou TRESSE_DATA_DIR).
    let tools = if tresse_ipc::explicit_data_dir().is_some() {
        data.join("outils")
    } else {
        app.path().app_local_data_dir()?.join("outils")
    };
    // Dossier de travail des téléchargements (ADR-0017) : fichiers partiels et fichiers de
    // travail de yt-dlp ; seul le fichier terminé rejoint sa destination. Local, comme les outils.
    let temp = if tresse_ipc::explicit_data_dir().is_some() {
        data.join("temp")
    } else {
        app.path().app_local_data_dir()?.join("temp")
    };
    let (service, actor, report) = queue::start(&queue::Config {
        database: data.join("tresse.db"),
        user_downloads: downloads,
        tools: Some(tools),
        // IDM-REA n'existait que sous Windows : `%LOCALAPPDATA%\DownloadManager`.
        temp: Some(temp),
        idm_rea: if cfg!(windows) {
            Some(app.path().local_data_dir()?.join("DownloadManager"))
        } else {
            None
        },
    })?;
    tauri::async_runtime::spawn(actor);
    autostart::follow(&service);
    match tresse_service::browser::serve(&data, service.clone()) {
        Ok(server) => {
            tauri::async_runtime::spawn(server);
        }
        // Le canal reste fermé : l'application marche, sans liaison avec le navigateur.
        Err(error) => warn(&format!("Tresse : canal du navigateur fermé ({error}).")),
    }
    let registered = register_browser_host(&data);
    let noted = service.clone();
    tauri::async_runtime::spawn(async move {
        // Affiché par "Navigateur : relié" et les réglages.
        let _ = noted
            .note_browser(tresse_service::BrowserNote::Registered(registered))
            .await;
    });
    if !report.orphan_partials.is_empty() || report.missing_partials > 0 || report.skipped > 0 {
        // Rien n'est supprimé : le compte rendu est seulement signalé (journal en phase 8).
        let _ = writeln!(
            std::io::stderr().lock(),
            "Tresse : {} fichier(s) partiel(s) orphelin(s), {} partiel(s) disparu(s), {} ligne(s) \
             illisible(s).",
            report.orphan_partials.len(),
            report.missing_partials,
            report.skipped
        );
    }
    Ok(service)
}

/// Instance unique (UI-08) : si Tresse tourne déjà, lui demander de revenir au premier plan, puis
/// s'arrêter. Aucune réponse en 300 ms : on démarre.
fn another_instance_answered() -> bool {
    let Some(data) = tresse_ipc::data_dir() else {
        return false;
    };
    let Ok(secret) = tresse_ipc::Secret::load(&tresse_ipc::secret_path(&data)) else {
        return false;
    };
    let endpoint = tresse_ipc::Endpoint::for_data_dir(&data);
    tresse_ipc::connect(&endpoint, &secret, Duration::from_millis(300))
        .and_then(|mut connection| connection.exchange(br#"{"type":"activate"}"#))
        .is_ok()
}

/// Déclare l'hôte natif aux navigateurs installés (T4.4), s'il est installé à côté de
/// l'application ; refait à chaque démarrage (l'application a pu être déplacée). Vrai si au moins un
/// navigateur le connaît.
fn register_browser_host(data: &Path) -> bool {
    let Some(host) = navigateurs::host_program() else {
        return false;
    };
    let manifest = navigateurs::manifest(&host);
    #[cfg(windows)]
    let done = tresse_sys::browsers::register(&manifest, data);
    #[cfg(not(windows))]
    let done = {
        let _ = data;
        match tresse_sys::browsers::config_home() {
            Some(config) => tresse_sys::browsers::register(
                &manifest,
                &config,
                tresse_sys::browsers::home_dir().as_deref(),
            ),
            None => tresse_sys::browsers::Registration::default(),
        }
    };
    if !done.failed.is_empty() {
        warn(&format!(
            "Tresse : hôte du navigateur non déclaré pour {} navigateur(s).",
            done.failed.len()
        ));
    }
    !done.written.is_empty()
}

fn warn(line: &str) {
    // Pas de console sous Windows en mode release : le journal garde la trace.
    tracing::warn!(detail = ?line, "avertissement de l'application");
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}
