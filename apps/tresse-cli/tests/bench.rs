//! Bancs B-01 à B-05 et budgets PERF-01 à PERF-03 (`docs/03-methodologie.md`, section 8), à lancer
//! à la main, en mode release, machine au repos :
//! `cargo test -p tresse-cli --release --test bench -- --ignored --nocapture --test-threads 1`.
//!
//! Le contenu servi est pseudo-aléatoire : incompressible, il ne profite pas d'un système de fichiers
//! qui compresse (btrfs `compress=zstd`). Les fichiers sont écrits dans `TRESSE_BENCH_DIR`, sinon dans
//! le dossier temporaire de `target` (sur disque, comme la référence `dd`). Médiane et étendue de 5
//! exécutions par cas.

#[cfg(test)]
mod bench {
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use bytes::Bytes;
    use serde_json::Value;
    use tresse_testkit::{FakeServer, FileSpec};

    const MIB: usize = 1024 * 1024;
    const RUNS: usize = 5;

    fn dir() -> PathBuf {
        std::env::var_os("TRESSE_BENCH_DIR")
            .map_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")), PathBuf::from)
            .join("bancs")
    }

    fn fresh_dir() -> PathBuf {
        let target = dir();
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(&target).unwrap();
        target
    }

    /// Contenu pseudo-aléatoire (xorshift), incompressible.
    fn content(len: usize) -> Bytes {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut data = Vec::with_capacity(len + 8);
        while data.len() < len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            data.extend_from_slice(&state.to_le_bytes());
        }
        data.truncate(len);
        data.into()
    }

    /// Médiane, minimum, maximum.
    fn stats(values: &mut [f64]) -> (f64, f64, f64) {
        values.sort_by(f64::total_cmp);
        (
            values[values.len() / 2],
            values[0],
            values[values.len() - 1],
        )
    }

    fn line(text: &str) {
        let _ = writeln!(std::io::stderr(), "{text}");
    }

    fn json_event(stdout: &[u8], name: &str) -> Value {
        String::from_utf8_lossy(stdout)
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| v["event"] == name)
            .unwrap_or_else(|| panic!("pas d'événement {name}"))
    }

    fn number(event: &Value, key: &str) -> f64 {
        event[key].as_f64().unwrap_or(f64::NAN)
    }

    /// Pic de mémoire résidente d'un processus en cours, relevé toutes les 100 ms (B-03).
    async fn watch_rss(child: &mut std::process::Child) -> Vec<f64> {
        let status = format!("/proc/{}/status", child.id());
        let mut samples = Vec::new();
        while child.try_wait().unwrap().is_none() {
            if let Ok(text) = std::fs::read_to_string(&status)
                && let Some(kib) = text
                    .lines()
                    .find_map(|l| l.strip_prefix("VmRSS:"))
                    .and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok())
            {
                samples.push(kib / 1024.0);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        samples
    }

    struct Measure {
        rate_mib: f64,
        seconds: f64,
        cpu: f64,
        rss_mib: f64,
        reads: f64,
        writes: f64,
    }

    fn get_once(url: &str, connections: u8, limit_kib: Option<u64>) -> Measure {
        let target = fresh_dir();
        let mut command = Command::new(env!("CARGO_BIN_EXE_tresse-cli"));
        command
            .args(["get", url, "--json", "--connexions"])
            .arg(connections.to_string())
            .arg("--dossier")
            .arg(&target)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(limit) = limit_kib {
            command.arg("--limite").arg(limit.to_string());
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        let done = json_event(&output.stdout, "finished");
        Measure {
            rate_mib: number(&done, "bytesPerSecond") / 1_048_576.0,
            seconds: number(&done, "seconds"),
            cpu: number(&done, "cpuSeconds"),
            rss_mib: number(&done, "peakRssKib") / 1024.0,
            reads: number(&done, "readCalls"),
            writes: number(&done, "writeCalls"),
        }
    }

    /// Lancement mesuré sur un fil bloquant : les fils de l'exécuteur restent au faux serveur.
    async fn measured(url: String, connections: u8, limit_kib: Option<u64>) -> Measure {
        tokio::task::spawn_blocking(move || get_once(&url, connections, limit_kib))
            .await
            .unwrap()
    }

    /// Débit d'écriture séquentielle de référence (PERF-01) : `dd` du même contenu, synchronisé.
    fn dd_rate(source: &Path, size: usize) -> f64 {
        let target = dir().join("dd.bin");
        let start = Instant::now();
        let status = Command::new("dd")
            .arg(format!("if={}", source.display()))
            .arg(format!("of={}", target.display()))
            .args(["bs=4M", "conv=fdatasync", "status=none"])
            .status()
            .unwrap();
        assert!(status.success());
        let seconds = start.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(target);
        #[expect(clippy::cast_precision_loss, reason = "tailles de banc < 2^52")]
        let rate = size as f64 / seconds / 1_048_576.0;
        rate
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "banc de performance : long, à lancer à la main en mode release"]
    async fn b_01_b_02_b_03_throughput_cpu_syscalls_and_memory() {
        let server = FakeServer::start().await.unwrap();
        line("B-01 / B-02 (médiane [min - max] de 5 exécutions) :");
        line(
            "| Taille | Connexions | Débit (Mio/s) | Processeur (s) | Lectures / Gio | Écritures / Gio | Mémoire max (Mio) |",
        );
        line("|---|---|---|---|---|---|---|");
        for size_mib in [100, 1024] {
            let data = content(size_mib * MIB);
            server.serve("/banc.bin", FileSpec::new(data.clone()));
            let url = server.url("/banc.bin");
            for connections in [1_u8, 4, 8, 16] {
                let mut runs = Vec::new();
                for _ in 0..RUNS {
                    runs.push(measured(url.clone(), connections, None).await);
                }
                #[expect(clippy::cast_precision_loss, reason = "tailles de banc")]
                let per_gib = 1024.0 / size_mib as f64;
                let pick = |f: &dyn Fn(&Measure) -> f64| {
                    let mut values: Vec<f64> = runs.iter().map(f).collect();
                    stats(&mut values)
                };
                let (rate, low, high) = pick(&|m| m.rate_mib);
                let (cpu, _, _) = pick(&|m| m.cpu);
                let (reads, _, _) = pick(&|m| m.reads * per_gib);
                let (writes, _, _) = pick(&|m| m.writes * per_gib);
                let (rss, _, rss_max) = pick(&|m| m.rss_mib);
                line(&format!(
                    "| {size_mib} Mio | {connections} | {rate:.0} [{low:.0} - {high:.0}] | {cpu:.2} | {reads:.0} | {writes:.0} | {rss:.0} (max {rss_max:.0}) |"
                ));
            }
        }
        // PERF-01 : référence `dd` sur le même contenu (1 Gio), écrit puis synchronisé.
        let source = dir().join("source.bin");
        std::fs::write(&source, content(1024 * MIB)).unwrap();
        let mut rates: Vec<f64> = (0..RUNS).map(|_| dd_rate(&source, 1024 * MIB)).collect();
        let (dd, low, high) = stats(&mut rates);
        line(&format!(
            "PERF-01 : dd 1 Gio (bs=4M, conv=fdatasync) : {dd:.0} Mio/s [{low:.0} - {high:.0}]"
        ));
        let _ = std::fs::remove_file(source);
        // B-03 : mémoire résidente au fil d'un téléchargement de 1 Gio sur 8 connexions.
        let target = fresh_dir();
        let mut child = Command::new(env!("CARGO_BIN_EXE_tresse-cli"))
            .args([
                "get",
                &server.url("/banc.bin"),
                "--connexions",
                "8",
                "--dossier",
            ])
            .arg(&target)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut samples = watch_rss(&mut child).await;
        let count = samples.len();
        let (median, low, high) = stats(&mut samples);
        line(&format!(
            "B-03 : RSS pendant 1 Gio x 8 connexions, {count} relevés : médiane {median:.0} Mio [{low:.0} - {high:.0}]"
        ));
        // PERF-02 : processeur à 100 Mo/s (97 656 Kio/s), 1 Gio.
        let limited = measured(server.url("/banc.bin"), 8, Some(97_656)).await;
        line(&format!(
            "PERF-02 : 100 Mo/s pendant {:.1} s : {:.2} s de processeur, soit {:.1} % d'un coeur",
            limited.seconds,
            limited.cpu,
            limited.cpu / limited.seconds * 100.0
        ));
        let _ = std::fs::remove_dir_all(dir());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "banc de performance : long, à lancer à la main en mode release"]
    async fn three_downloads_of_eight_connections_for_perf_03() {
        let server = FakeServer::start().await.unwrap();
        let data = content(1024 * MIB);
        for n in 0..3 {
            server.serve(&format!("/gros{n}.bin"), FileSpec::new(data.clone()));
        }
        let target = fresh_dir();
        let urls: Vec<String> = (0..3)
            .map(|n| server.url(&format!("/gros{n}.bin")))
            .collect();
        let output = tokio::task::spawn_blocking(move || {
            Command::new(env!("CARGO_BIN_EXE_tresse-cli"))
                .arg("lot")
                .args(&urls)
                .args([
                    "--connexions",
                    "8",
                    "--simultanes",
                    "3",
                    "--json",
                    "--dossier",
                ])
                .arg(&target)
                .stderr(Stdio::null())
                .output()
        })
        .await
        .unwrap()
        .unwrap();
        assert!(output.status.success());
        let summary = json_event(&output.stdout, "summary");
        line(&format!(
            "PERF-03 : 3 x 1 Gio, 8 connexions chacun, par la file : {:.0} Mio/s, mémoire max {:.0} Mio, {:.2} s de processeur",
            number(&summary, "bytesPerSecond") / 1_048_576.0,
            number(&summary, "peakRssKib") / 1024.0,
            number(&summary, "cpuSeconds")
        ));
        let _ = std::fs::remove_dir_all(dir());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "banc de performance : long, à lancer à la main en mode release"]
    async fn b_05_a_thousand_small_files() {
        let server = FakeServer::start().await.unwrap();
        let data = content(100 * 1024);
        let urls: Vec<String> = (0..1000)
            .map(|n| {
                let path = format!("/petit-{n}.bin");
                server.serve(&path, FileSpec::new(data.clone()));
                server.url(&path)
            })
            .collect();
        let target = fresh_dir();
        let start = Instant::now();
        let output = tokio::task::spawn_blocking(move || {
            Command::new(env!("CARGO_BIN_EXE_tresse-cli"))
                .arg("lot")
                .args(&urls)
                .args(["--json", "--dossier"])
                .arg(&target)
                .stderr(Stdio::null())
                .output()
        })
        .await
        .unwrap()
        .unwrap();
        assert!(output.status.success());
        let elapsed = start.elapsed().as_secs_f64();
        let summary = json_event(&output.stdout, "summary");
        assert_eq!(summary["completed"], 1000);
        line(&format!(
            "B-05 : 1000 fichiers de 100 Kio par la file (3 simultanés) : {elapsed:.1} s, soit {:.1} ms par fichier ; {} connexions TCP ouvertes",
            elapsed,
            server.connections()
        ));
        let _ = std::fs::remove_dir_all(dir());
    }
}
