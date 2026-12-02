//! `tresse-cli lot <adresse>... [--connexions N] [--simultanes N] [--dossier D] [--json]` :
//! plusieurs fichiers par la file d'attente réelle, le même service que l'application (bancs de
//! mémoire et de processeur, téléchargements en série). La file est enregistrée dans
//! `<dossier>/.tresse-lot.db` ; `<dossier>/.tresse-lot.json` garde l'identifiant de chaque adresse
//! ajoutée : relancée sur le même dossier (après un arrêt brutal), la commande reprend ces
//! téléchargements au lieu de les ajouter une seconde fois.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tresse_api::{
    AddRequest, ApiError, BackendEvent, DownloadId, DownloadStatus, IdRequest, StartMode,
    UpdateSettingsRequest,
};
use tresse_service::ServiceHandle;
use tresse_service::queue::{self, Config};

use crate::{say, usage, warn};

/// Options de `lot`.
pub(crate) struct Options {
    urls: Vec<String>,
    dir: PathBuf,
    connections: u8,
    concurrent: u8,
    json: bool,
}

pub(crate) fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        urls: Vec::new(),
        dir: std::env::current_dir().map_err(|_| "dossier courant inutilisable")?,
        connections: 8,
        concurrent: 3,
        json: false,
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--json" => options.json = true,
            "--connexions" => {
                options.connections = number(iter.next(), "--connexions", 1..=16)?;
            }
            "--simultanes" => {
                options.concurrent = number(iter.next(), "--simultanes", 1..=10)?;
            }
            "--dossier" => {
                let value = iter.next().ok_or("--dossier attend un chemin")?;
                options.dir = std::path::absolute(value).map_err(|_| "--dossier illisible")?;
            }
            other if other.starts_with("--") => return Err(format!("option inconnue : {other}")),
            other => options.urls.push(other.to_owned()),
        }
    }
    if options.urls.is_empty() {
        return Err("au moins une adresse".to_owned());
    }
    Ok(options)
}

fn number(
    value: Option<&String>,
    name: &str,
    range: std::ops::RangeInclusive<u8>,
) -> Result<u8, String> {
    value
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|n| range.contains(n))
        .ok_or_else(|| format!("{name} : de {} à {}", range.start(), range.end()))
}

pub(crate) fn run(options: &Options) -> ExitCode {
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    else {
        warn("tresse-cli : impossible de démarrer.");
        return ExitCode::FAILURE;
    };
    if std::fs::create_dir_all(&options.dir).is_err() {
        warn("tresse-cli : impossible de créer le dossier.");
        return ExitCode::FAILURE;
    }
    let config = Config {
        database: options.dir.join(".tresse-lot.db"),
        user_downloads: options.dir.clone(),
        // La ligne de commande ne télécharge que des fichiers.
        tools: None,
        idm_rea: None,
        temp: None,
    };
    let (service, actor, _report) = match queue::start(&config) {
        Ok(started) => started,
        Err(error) => {
            warn(&format!("tresse-cli : {error}"));
            return ExitCode::FAILURE;
        }
    };
    let start = Instant::now();
    let outcome = runtime.block_on(async {
        let actor = tokio::spawn(actor);
        let outcome = download_all(&service, options).await;
        // Même en cas d'erreur : progression enregistrée, base fermée.
        let _ = service.shutdown().await;
        let _ = actor.await;
        outcome
    });
    match outcome {
        Ok((completed, failed, bytes)) => {
            let seconds = start.elapsed().as_secs_f64();
            #[expect(
                clippy::cast_precision_loss,
                reason = "débit affiché, tailles bien en dessous de 2^52"
            )]
            let rate = bytes as f64 / seconds.max(f64::EPSILON);
            let used = usage();
            if options.json {
                say(&json!({
                    "event": "summary",
                    "completed": completed,
                    "failed": failed,
                    "bytes": bytes,
                    "seconds": seconds,
                    "bytesPerSecond": rate,
                    "cpuSeconds": used.cpu_seconds,
                    "peakRssKib": used.peak_rss_kib,
                    "readCalls": used.read_calls,
                    "writeCalls": used.write_calls,
                })
                .to_string());
            } else {
                warn(&format!(
                    "[+] {completed} terminé(s), {failed} en échec, {:.1} Mio/s",
                    rate / 1_048_576.0
                ));
            }
            if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            warn(&format!("[x] {}", error.message));
            ExitCode::FAILURE
        }
    }
}

/// Ajoute toutes les adresses et attend que chacune soit terminée ou en échec définitif.
async fn download_all(
    service: &ServiceHandle,
    options: &Options,
) -> Result<(usize, usize, u64), ApiError> {
    let mut settings = service.settings().await?;
    settings.max_concurrent_downloads = options.concurrent;
    settings.connections_per_download = options.connections;
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await?;
    let mut events = service.subscribe().await?.events;
    let mut known = read_known(&options.dir);
    let mut ids = HashSet::new();
    let mut settled = HashSet::new();
    for url in &options.urls {
        // Adresse déjà ajoutée (relance) : reprise plutôt que doublon.
        let previous = match known.get(url) {
            Some(id) => service.get(IdRequest { id: id.clone() }).await.ok(),
            None => None,
        };
        if let Some(previous) = previous {
            if previous.status == DownloadStatus::Completed {
                settled.insert(previous.id.clone());
            } else {
                service
                    .start(IdRequest {
                        id: previous.id.clone(),
                    })
                    .await?;
            }
            ids.insert(previous.id);
            continue;
        }
        let added = service
            .add(AddRequest {
                url: url.clone(),
                save_dir: Some(options.dir.to_string_lossy().into_owned()),
                file_name: None,
                start_mode: StartMode::Now,
            })
            .await?;
        known.insert(url.clone(), added.id.clone());
        // Écrit aussitôt : un arrêt brutal juste après ne fait pas ajouter l'adresse deux fois.
        if write_known(&options.dir, &known).is_err() {
            warn("tresse-cli : correspondance des adresses non enregistrée.");
        }
        ids.insert(added.id);
    }
    while settled.len() < ids.len() {
        match events.recv().await {
            Ok(BackendEvent::DownloadFinished { id } | BackendEvent::DownloadFailed { id, .. })
                if ids.contains(&id) && settled.insert(id.clone()) =>
            {
                report(service, &id, options.json).await;
            }
            // Événements perdus (abonné en retard) : on relit l'état de chacun.
            Err(RecvError::Lagged(_)) => {
                for id in &ids {
                    if is_settled(service, id).await && settled.insert(id.clone()) {
                        report(service, id, options.json).await;
                    }
                }
            }
            Err(RecvError::Closed) => break,
            Ok(_) => {}
        }
    }
    let (mut completed, mut failed, mut bytes) = (0, 0, 0_u64);
    for id in &ids {
        let snapshot = service.get(IdRequest { id: id.clone() }).await?;
        if snapshot.status == DownloadStatus::Completed {
            completed += 1;
            bytes = bytes.saturating_add(snapshot.downloaded_bytes);
        } else {
            failed += 1;
        }
    }
    Ok((completed, failed, bytes))
}

/// Fichier des adresses déjà ajoutées.
const KNOWN_FILE: &str = ".tresse-lot.json";

/// Adresses déjà ajoutées dans ce dossier (fichier absent ou illisible : aucune).
fn read_known(dir: &Path) -> HashMap<String, DownloadId> {
    std::fs::read(dir.join(KNOWN_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Écrit dans un fichier voisin puis renomme : jamais de fichier à moitié écrit.
fn write_known(dir: &Path, known: &HashMap<String, DownloadId>) -> std::io::Result<()> {
    let temporary = dir.join(".tresse-lot.json.tmp");
    std::fs::write(&temporary, serde_json::to_vec(known)?)?;
    std::fs::rename(temporary, dir.join(KNOWN_FILE))
}

async fn is_settled(service: &ServiceHandle, id: &DownloadId) -> bool {
    service
        .get(IdRequest { id: id.clone() })
        .await
        .is_ok_and(|s| matches!(s.status, DownloadStatus::Completed | DownloadStatus::Failed))
}

async fn report(service: &ServiceHandle, id: &DownloadId, json: bool) {
    let Ok(snapshot) = service.get(IdRequest { id: id.clone() }).await else {
        return;
    };
    let name = snapshot.file_name.unwrap_or(snapshot.display_name);
    match (&snapshot.failure, json) {
        (None, true) => say(&json!({ "event": "finished", "fileName": name }).to_string()),
        (Some(failure), true) => say(
            &json!({ "event": "failed", "fileName": name, "error": failure.message }).to_string(),
        ),
        (None, false) => warn(&format!("[+] {name}")),
        (Some(failure), false) => warn(&format!("[x] {name} : {}", failure.message)),
    }
}
