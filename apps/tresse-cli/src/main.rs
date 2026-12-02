//! Ligne de commande de Tresse.
//!
//! `tresse-cli get <adresse> [--connexions N] [--dossier D] [--limite Kio/s] [--etat F] [--json]`
//! télécharge un fichier (T2.9) : progression lisible sur la sortie d'erreur, ou lignes JSON sur la
//! sortie standard avec `--json` (bancs). La progression est enregistrée dans une base d'état
//! (`<dossier>/.tresse-etat.db` par défaut) : relancer la même commande reprend un téléchargement
//! interrompu, même tué. Codes de sortie : 0 réussite, 1 échec du téléchargement, 2 usage.
//!
//! `tresse-cli lot <adresse>... [--connexions N] [--simultanes N] [--dossier D] [--json]` passe par
//! la file d'attente réelle de l'application (voir `lot.rs`).

mod lot;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::json;
use tresse_core::{ConnectionCount, HttpUrl, SaveDir, SpeedLimit};
use tresse_service::direct::{self, GetEvent, GetRequest};

const USAGE: &str = "Usage : tresse-cli get <adresse> [--connexions N] [--dossier D] \
[--limite Kio/s] [--etat F] [--json]
       tresse-cli lot <adresse>... [--connexions N] [--simultanes N] [--dossier D] [--json]
       tresse-cli --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            say(&format!("tresse-cli {}", env!("CARGO_PKG_VERSION")));
            ExitCode::SUCCESS
        }
        Some("get") => match parse(args.get(1..).unwrap_or_default()) {
            Ok(options) => get(options),
            Err(message) => {
                warn(&format!("tresse-cli : {message}\n{USAGE}"));
                ExitCode::from(2)
            }
        },
        Some("lot") => match lot::parse(args.get(1..).unwrap_or_default()) {
            Ok(options) => lot::run(&options),
            Err(message) => {
                warn(&format!("tresse-cli : {message}\n{USAGE}"));
                ExitCode::from(2)
            }
        },
        _ => {
            warn(USAGE);
            ExitCode::from(2)
        }
    }
}

/// Options de `get`.
struct Options {
    request: GetRequest,
    json: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut url = None;
    let mut connections = ConnectionCount::DEFAULT;
    let mut dir = None;
    let mut limit = SpeedLimit::Unlimited;
    let mut state = None;
    let mut json = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--connexions" => {
                let value = iter.next().ok_or("--connexions attend un nombre")?;
                connections = value
                    .parse::<u8>()
                    .ok()
                    .and_then(|n| ConnectionCount::new(n).ok())
                    .ok_or("--connexions : de 1 à 16")?;
            }
            "--dossier" => {
                let value = iter.next().ok_or("--dossier attend un chemin")?;
                let path = std::path::absolute(value).map_err(|_| "--dossier illisible")?;
                dir = Some(SaveDir::new(path).map_err(|_| "--dossier : chemin invalide")?);
            }
            "--limite" => {
                let value = iter.next().ok_or("--limite attend des Kio/s")?;
                let kib: u64 = value.parse().map_err(|_| "--limite : nombre de Kio/s")?;
                limit = SpeedLimit::from_bytes_per_second(kib.saturating_mul(1024));
            }
            "--etat" => {
                let value = iter.next().ok_or("--etat attend un fichier")?;
                state = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => return Err(format!("option inconnue : {other}")),
            other => {
                if url.is_some() {
                    return Err("une seule adresse à la fois".to_owned());
                }
                url = Some(HttpUrl::parse(other).map_err(|_| "adresse http(s) invalide")?);
            }
        }
    }
    let url = url.ok_or("adresse manquante")?;
    let dir = dir
        .or_else(direct::current_dir)
        .ok_or("dossier courant inutilisable")?;
    let state = state.unwrap_or_else(|| direct::default_state(&dir));
    Ok(Options {
        request: GetRequest {
            url,
            dir,
            connections,
            limit,
            state: Some(state),
        },
        json,
    })
}

fn get(options: Options) -> ExitCode {
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    else {
        warn("tresse-cli : impossible de démarrer.");
        return ExitCode::FAILURE;
    };
    let json = options.json;
    let start = Instant::now();
    let result = runtime.block_on(direct::get(options.request, |event| report(&event, json)));
    match result {
        Ok(outcome) => {
            let seconds = start.elapsed().as_secs_f64();
            #[expect(
                clippy::cast_precision_loss,
                reason = "débit affiché, tailles bien en dessous de 2^52"
            )]
            let rate = outcome.size as f64 / seconds.max(f64::EPSILON);
            if json {
                let used = usage();
                say(&json!({
                    "event": "finished",
                    "path": outcome.path.display().to_string(),
                    "size": outcome.size,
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
                    "[+] {} ({} octets, {:.1} Mio/s)",
                    outcome.path.display(),
                    outcome.size,
                    rate / 1_048_576.0
                ));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if json {
                say(&json!({ "event": "failed", "error": error.to_string() }).to_string());
            }
            warn(&format!("[x] {error}"));
            ExitCode::FAILURE
        }
    }
}

fn report(event: &GetEvent, json: bool) {
    match (event, json) {
        (
            GetEvent::Started {
                file_name,
                size,
                resumed_from,
            },
            true,
        ) => say(&json!({
            "event": "started",
            "fileName": file_name,
            "size": size,
            "resumedFrom": resumed_from,
        })
        .to_string()),
        (GetEvent::Progress { received, total }, true) => say(&json!({
            "event": "progress",
            "received": received,
            "total": total,
        })
        .to_string()),
        (
            GetEvent::Started {
                file_name,
                resumed_from,
                ..
            },
            false,
        ) => warn(&format!("[*] {file_name} (repris à {resumed_from} octets)")),
        (GetEvent::Progress { received, total }, false) => match total {
            Some(total) => warn(&format!("[*] {received} / {total} octets")),
            None => warn(&format!("[*] {received} octets")),
        },
    }
}

/// Consommation du processus, pour les bancs (Linux : `/proc/self` ; ailleurs, absente).
pub(crate) struct Usage {
    /// Temps processeur, utilisateur + système.
    pub cpu_seconds: Option<f64>,
    /// Pic de mémoire résidente.
    pub peak_rss_kib: Option<u64>,
    /// Appels système de lecture (`syscr`).
    pub read_calls: Option<u64>,
    /// Appels système d'écriture (`syscw`).
    pub write_calls: Option<u64>,
}

pub(crate) fn usage() -> Usage {
    let cpu_seconds = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|stat| {
            // Après le nom entre parenthèses : champs 14 (utime) et 15 (stime) en tops d'horloge.
            let after = stat.rsplit_once(')')?.1;
            let fields: Vec<&str> = after.split_whitespace().collect();
            let utime: f64 = fields.get(11)?.parse().ok()?;
            let stime: f64 = fields.get(12)?.parse().ok()?;
            // 100 tops par seconde sur Linux x86_64 (USER_HZ).
            Some((utime + stime) / 100.0)
        });
    let field = |file: &str, name: &str| -> Option<u64> {
        std::fs::read_to_string(file)
            .ok()?
            .lines()
            .find_map(|line| line.strip_prefix(name))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    Usage {
        cpu_seconds,
        peak_rss_kib: field("/proc/self/status", "VmHWM:"),
        read_calls: field("/proc/self/io", "syscr:"),
        write_calls: field("/proc/self/io", "syscw:"),
    }
}

pub(crate) fn say(line: &str) {
    // Sortie standard fermée (tube rompu) : rien d'autre à faire.
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

pub(crate) fn warn(line: &str) {
    // Sortie d'erreur fermée : le code de sortie porte l'information.
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}
