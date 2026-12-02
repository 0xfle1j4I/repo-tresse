//! Arrêts brutaux (critère de sortie de la phase 2) : `tresse-cli get` est tué (SIGKILL sous Linux,
//! `TerminateProcess` sous Windows) à des moments au hasard, puis relancé ; chaque relance reprend
//! grâce à la base d'état, et le fichier final est identique octet pour octet à la source.
//!
//! Chaque arrêt tombe entre 1,2 et 3 secondes après la première progression durable annoncée
//! (ligne `progress`) : après une synchronisation et son écriture en base (regroupée, une par
//! seconde au plus), quelle que soit la charge de la machine (un délai compté depuis le lancement
//! tombait, sur une machine chargée, avant toute synchronisation). Le test exige que des relances
//! aient réellement repris (`resumedFrom` > 0), pas seulement un fichier final juste.
//!
//! Par défaut : 12 arrêts au plus sur 64 Mio, 1 Mio/s par connexion (CI). Critère complet :
//! `TRESSE_KILL_COUNT=100 TRESSE_KILL_MIB=1024 TRESSE_KILL_RATE_KIB=2048 cargo test -p tresse-cli
//! --release --test kill -- --nocapture`.

#[cfg(test)]
mod kill {
    use std::io::{BufRead as _, Write as _};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use bytes::Bytes;
    use serde_json::Value;
    use tresse_testkit::{FakeServer, FileSpec};

    fn setting(name: &str, default: usize) -> usize {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    }

    /// Générateur pseudo-aléatoire (xorshift) : délais variés sans dépendance.
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn content(len: usize) -> Bytes {
        let mut random = Random(0x9e37_79b9_7f4a_7c15);
        let mut data = Vec::with_capacity(len);
        while data.len() < len {
            data.extend_from_slice(&random.next().to_le_bytes());
        }
        data.truncate(len);
        data.into()
    }

    /// Octets repris par un lancement, d'après sa ligne JSON `started`.
    fn resumed_from(lines: &[String]) -> u64 {
        lines
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|event| event["event"] == "started")
            .and_then(|event| event["resumedFrom"].as_u64())
            .unwrap_or(0)
    }

    /// Lit les lignes de `child` jusqu'à la première progression durable (ou la fin du programme) ;
    /// renvoie les lignes lues et le reste à venir.
    async fn until_progress(
        child: &mut std::process::Child,
    ) -> (Vec<String>, mpsc::Receiver<String>) {
        let stdout = child.stdout.take().unwrap();
        let (lines, received) = mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
            {
                if lines.send(line).is_err() {
                    return;
                }
            }
        });
        tokio::task::spawn_blocking(move || {
            let mut seen = Vec::new();
            while let Ok(line) = received.recv_timeout(Duration::from_secs(120)) {
                let progress = serde_json::from_str::<Value>(&line)
                    .is_ok_and(|event| event["event"] == "progress");
                seen.push(line);
                if progress {
                    break;
                }
            }
            (seen, received)
        })
        .await
        .unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn every_interrupted_download_resumes_to_an_identical_file() {
        let kills = setting("TRESSE_KILL_COUNT", 12);
        let size = setting("TRESSE_KILL_MIB", 64) * 1024 * 1024;
        let rate = setting("TRESSE_KILL_RATE_KIB", 1024) * 1024;
        let data = content(size);
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(u64::try_from(rate).unwrap());
        server.serve("/kill.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let url = server.url("/kill.bin");
        let binary = env!("CARGO_BIN_EXE_tresse-cli");
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| {
            u64::try_from(d.as_nanos() % u128::from(u64::MAX)).unwrap_or(1)
        });
        let mut random = Random(seed | 1);
        let start = Instant::now();
        let (mut done, mut resumed_runs) = (0, 0);
        let mut finished_early = false;
        while done < kills {
            let mut child = Command::new(binary)
                .args(["get", &url, "--connexions", "4", "--json", "--dossier"])
                .arg(dir.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let (mut lines, rest) = until_progress(&mut child).await;
            let wait = Duration::from_millis(1200 + random.next() % 1800);
            tokio::time::sleep(wait).await;
            finished_early = child.try_wait().unwrap().is_some();
            if !finished_early {
                child.kill().unwrap();
            }
            tokio::task::spawn_blocking(move || child.wait())
                .await
                .unwrap()
                .unwrap();
            lines.extend(rest.try_iter());
            if resumed_from(&lines) > 0 {
                resumed_runs += 1;
            }
            if finished_early {
                // Terminé avant d'être tué : plus rien à interrompre.
                break;
            }
            done += 1;
        }
        // Dernière relance, jusqu'au bout.
        let output = Command::new(binary)
            .args(["get", &url, "--connexions", "4", "--json", "--dossier"])
            .arg(dir.path())
            .stderr(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.status);
        let last: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        if !finished_early && resumed_from(&last) > 0 {
            resumed_runs += 1;
        }
        let finished = std::fs::read(dir.path().join("kill.bin")).unwrap();
        assert_eq!(finished.len(), data.len());
        assert!(finished == data, "contenu différent de la source");
        let leftovers: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| {
                let partial = std::path::Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("part"));
                partial || name.contains(" (1)")
            })
            .collect();
        assert_eq!(leftovers, Vec::<String>::new(), "fichiers en trop");
        // Arrêts après une synchronisation écrite en base : les relances DOIVENT reprendre (au
        // moins la moitié, même sur une machine très chargée).
        assert!(
            done < 3 || 2 * resumed_runs >= done,
            "{done} arrêts et seulement {resumed_runs} relances reprises"
        );
        // Trace utile pour le compte rendu du critère de sortie.
        let _ = writeln!(
            std::io::stderr(),
            "[+] {done} arrêts brutaux, {resumed_runs} relances reprises, {} Mio, {:.1} s",
            size / 1024 / 1024,
            start.elapsed().as_secs_f64()
        );
    }
}
