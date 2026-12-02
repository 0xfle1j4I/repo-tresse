//! Hôte de messagerie native de Tresse, lancé par le navigateur pour chaque message de l'extension
//! (T4.3) : lit un message (longueur + JSON) sur l'entrée standard, le relaie à l'application par le
//! canal local authentifié (ADR-0006), renvoie sa réponse sur la sortie standard. L'application qui
//! ne tourne pas est lancée, sauf pour `ping` et `prepare` (BRW-10).
//!
//! Un fil, des lectures bornées, une sortie rapide ; aucune journalisation de contenu (les messages
//! portent des cookies). La sortie standard est réservée au protocole du navigateur.
//!
//! Variables (tests, installation particulière) : `TRESSE_DATA_DIR` (dossier de données),
//! `TRESSE_APP` (programme de l'application), `TRESSE_HOST_PATIENCE_MS` (attente du démarrage).

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use tresse_ipc::{
    BrowserReply, BrowserRequest, Endpoint, IpcError, MAX_LINKS_REQUEST, MAX_REPLY, Secret,
    connect, data_dir, read_frame, secret_path, write_frame,
};

/// Un hôte bloqué ne reste jamais : le navigateur en lance un par message.
const WATCHDOG: Duration = Duration::from_secs(60);
/// Attente d'une application déjà lancée.
const RUNNING_PATIENCE: Duration = Duration::from_millis(500);
/// Attente d'une application qu'on vient de lancer.
const STARTUP_PATIENCE: Duration = Duration::from_secs(20);

fn main() -> ExitCode {
    std::thread::spawn(|| {
        std::thread::sleep(WATCHDOG);
        std::process::exit(1);
    });
    let request = match read_frame(&mut std::io::stdin().lock(), MAX_LINKS_REQUEST) {
        Ok(Some(request)) => request,
        // Le navigateur a fermé le canal sans rien envoyer.
        Ok(None) => return ExitCode::SUCCESS,
        Err(_) => {
            answer(&BrowserReply::refused("Message illisible.").to_json());
            return ExitCode::FAILURE;
        }
    };
    answer(&relay(&request));
    ExitCode::SUCCESS
}

/// Écrit la réponse ; navigateur parti : plus personne à prévenir.
fn answer(reply: &[u8]) {
    let mut output = std::io::stdout().lock();
    let _ = write_frame(&mut output, reply, MAX_REPLY);
    let _ = output.flush();
}

fn refused(message: &str) -> Vec<u8> {
    BrowserReply::refused(message).to_json()
}

/// Relaie la requête ; la réponse de l'application est renvoyée telle quelle (déjà bornée).
fn relay(request: &[u8]) -> Vec<u8> {
    // Message invalide : refusé ici, sans lancer l'application pour rien.
    let Ok(parsed) = BrowserRequest::parse(request) else {
        return refused("Message illisible.");
    };
    let Some(data) = data_dir() else {
        return refused("Dossier de Tresse introuvable.");
    };
    let endpoint = Endpoint::for_data_dir(&data);
    let secret_file = secret_path(&data);
    let running = Secret::load(&secret_file)
        .ok()
        .and_then(|secret| connect(&endpoint, &secret, RUNNING_PATIENCE).ok());
    let mut connection = match running {
        Some(connection) => connection,
        None if parsed.spares_the_application() => return BrowserReply::ok(false).to_json(),
        None => match start_and_connect(&endpoint, &secret_file) {
            Ok(connection) => connection,
            Err(IpcError::ImpostorServer) => {
                return refused("Le canal local ne répond pas comme Tresse : demande refusée.");
            }
            Err(_) => return refused("Tresse n'a pas pu démarrer."),
        },
    };
    match connection.exchange(request) {
        Ok(reply) => reply,
        Err(_) => refused("Tresse n'a pas répondu."),
    }
}

/// Lance l'application puis attend son canal (et son secret, créé au premier lancement).
fn start_and_connect(
    endpoint: &Endpoint,
    secret_file: &std::path::Path,
) -> Result<tresse_ipc::Connection, IpcError> {
    start_application()?;
    let patience = std::env::var("TRESSE_HOST_PATIENCE_MS")
        .ok()
        .and_then(|millis| millis.parse().ok())
        .map_or(STARTUP_PATIENCE, Duration::from_millis);
    let deadline = std::time::Instant::now() + patience;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match Secret::load(secret_file) {
            Ok(secret) => return connect(endpoint, &secret, left),
            Err(_) if !left.is_zero() => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => return Err(error),
        }
    }
}

/// Programme de l'application : à côté de l'hôte (même installation).
fn application() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TRESSE_APP").map(PathBuf::from) {
        return Some(path);
    }
    let name = if cfg!(windows) {
        "tresse-desktop.exe"
    } else {
        "tresse-desktop"
    };
    Some(std::env::current_exe().ok()?.with_file_name(name))
}

/// Lance l'application détachée de l'hôte : elle n'hérite pas des canaux du navigateur et survit
/// à la fin de l'hôte.
fn start_application() -> Result<(), IpcError> {
    let program = application().ok_or(IpcError::Unreachable)?;
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS
        const DETACHED: u32 = 0x0000_0200 | 0x0000_0008;
        // Firefox place l'hôte dans un job object qu'il tue à la fin de l'échange, enfants compris :
        // sans CREATE_BREAKAWAY_FROM_JOB, l'application lancée ici mourait quelques secondes après
        // (recette Windows 10, 0.1.0 ; MDN, "Native messaging", "Closing the native app"). Un job qui
        // interdit d'en sortir refuse ce drapeau (accès refusé) : nouvel essai sans lui.
        const BREAKAWAY: u32 = 0x0100_0000;
        command.creation_flags(DETACHED | BREAKAWAY);
        match command.spawn() {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                command.creation_flags(DETACHED);
            }
            Err(error) => return Err(error.into()),
        }
    }
    command.spawn()?;
    Ok(())
}
