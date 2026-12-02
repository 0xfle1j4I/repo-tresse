//! Chaos (T8.6). La file réelle (`tresse-cli lot`, le même service que l'application) est tuée
//! brutalement à répétition (SIGKILL sous Linux, `TerminateProcess` sous Windows, comme
//! `taskkill /F`) pendant quatre téléchargements, puis relancée : la base d'état survit (NEW-17), les
//! relances reprennent, les fichiers finaux sont identiques à leurs sources. Linux : un disque plein,
//! avant ou pendant un téléchargement, est refusé proprement puis surmonté une fois la place libérée.
//!
//! Par défaut (CI) : 4 arrêts, 4 fichiers de 24 Mio à 1 Mio/s. Campagne : `TRESSE_CHAOS_KILLS=100
//! TRESSE_CHAOS_MIB=256 cargo test -p tresse-cli --release --test chaos -- --nocapture`. Le disque
//! plein (`--ignored`) monte un tmpfs de 64 Mio dans un espace de noms utilisateur (`unshare -rm`,
//! sans droits root).

#[cfg(test)]
mod chaos {
    use std::io::Write as _;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use bytes::Bytes;
    use tresse_testkit::{FakeServer, FileSpec};

    const MIB: usize = 1024 * 1024;

    fn setting(name: &str, default: usize) -> usize {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    }

    /// Générateur pseudo-aléatoire (xorshift).
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn content(len: usize, seed: u64) -> Bytes {
        let mut random = Random(0x9e37_79b9_7f4a_7c15 ^ seed);
        let mut data = Vec::with_capacity(len + 8);
        while data.len() < len {
            data.extend_from_slice(&random.next().to_le_bytes());
        }
        data.truncate(len);
        data.into()
    }

    /// Début de la plage demandée (`bytes=N-...`).
    fn range_start(range: &str) -> Option<u64> {
        range
            .strip_prefix("bytes=")?
            .split('-')
            .next()?
            .parse()
            .ok()
    }

    /// Adresses enregistrées par `lot` (toutes ajoutées).
    fn mapped(dir: &Path) -> usize {
        std::fs::read(dir.join(".tresse-lot.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|value| value.as_object().map(serde_json::Map::len))
            .unwrap_or(0)
    }

    /// Une requête de transfert (pas la sonde `bytes=0-0`) reçue depuis la position `since` du journal.
    fn transferring(server: &FakeServer, since: usize) -> bool {
        server
            .log()
            .iter()
            .skip(since)
            .any(|request| request.method == "GET" && request.range.as_deref() != Some("bytes=0-0"))
    }

    fn lot(binary: &str, urls: &[String], dir: &Path) -> Command {
        let mut command = Command::new(binary);
        command
            .arg("lot")
            .args(urls)
            .args([
                "--simultanes",
                "4",
                "--connexions",
                "1",
                "--json",
                "--dossier",
            ])
            .arg(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_17_the_queue_survives_repeated_brutal_kills() {
        let kills = setting("TRESSE_CHAOS_KILLS", 4);
        let size = setting("TRESSE_CHAOS_MIB", 24) * MIB;
        let server = FakeServer::start().await.unwrap();
        let mut sources = Vec::new();
        let mut urls = Vec::new();
        for index in 0..4_u64 {
            let data = content(size, index + 1);
            let mut spec = FileSpec::new(data.clone());
            spec.bytes_per_second = Some(1024 * 1024);
            let path = format!("/chaos-{index}.bin");
            server.serve(&path, spec);
            urls.push(server.url(&path));
            sources.push((format!("chaos-{index}.bin"), data));
        }
        let dir = tempfile::tempdir().unwrap();
        let binary = env!("CARGO_BIN_EXE_tresse-cli");
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_secs());
        let mut random = Random(seed | 1);
        let start = Instant::now();
        let mut done = 0;
        while done < kills {
            let logged = server.log().len();
            let mut child = lot(binary, &urls, dir.path()).spawn().unwrap();
            // Tous les ajouts enregistrés et un transfert commencé (requête autre que la sonde
            // `bytes=0-0`), puis 3,5 à 5,5 s : des progressions écrites en base (synchronisées
            // toutes les 2 s, regroupées une fois par seconde). Compter depuis l'enregistrement
            // des adresses ne suffisait pas : sur un runner Windows lent, 4 arrêts sans aucune
            // progression écrite (CI du 2026-12-02).
            let deadline = Instant::now() + Duration::from_secs(30);
            while (mapped(dir.path()) < urls.len() || !transferring(&server, logged))
                && Instant::now() < deadline
                && child.try_wait().unwrap().is_none()
            {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let wait = Duration::from_millis(3500 + random.next() % 2000);
            tokio::time::sleep(wait).await;
            if child.try_wait().unwrap().is_some() {
                // Terminé avant d'être tué : plus rien à interrompre.
                break;
            }
            child.kill().unwrap();
            child.wait().unwrap();
            done += 1;
        }
        // Dernière relance, jusqu'au bout.
        let status = lot(binary, &urls, dir.path()).status().unwrap();
        assert!(status.success(), "{status:?}");

        for (name, data) in &sources {
            let written = std::fs::read(dir.path().join(name)).unwrap();
            assert!(written == data.as_ref(), "{name} différent de sa source");
        }
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        for name in &names {
            assert!(
                !Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("part"))
                    && !name.contains(" (1)")
                    && !name.contains(".abimee-"),
                "reste ou doublon : {name} ({names:?})"
            );
        }
        // Une seule connexion par fichier : une plage qui ne commence pas à 0 vient d'une reprise.
        let resumed = server
            .log()
            .iter()
            .filter_map(|request| request.range.as_deref().and_then(range_start))
            .filter(|start| *start > 0)
            .count();
        assert!(
            done < 2 || resumed >= done,
            "{done} arrêts et seulement {resumed} reprises en milieu de fichier"
        );
        let _ = writeln!(
            std::io::stderr(),
            "[+] {done} arrêts brutaux de la file, {resumed} reprises, 4 x {} Mio, {:.1} s",
            size / MIB,
            start.elapsed().as_secs_f64()
        );
    }

    /// Joué dans l'espace de noms : tmpfs de 64 Mio, puis les trois étapes ; "OK" à la fin.
    #[cfg(target_os = "linux")]
    const DISK_SCRIPT: &str = r#"
set -u
mnt=$1 cli=$2 big=$3 url=$4 expected=$5 out=$6
mount -t tmpfs -o size=64m tmpfs "$mnt" || { echo "tmpfs impossible"; exit 90; }
# 1. Trop gros pour la place libre : refusé avant d'écrire.
if "$cli" get "$big" --dossier "$mnt" > "$out/refus.txt" 2>&1; then echo "gros fichier accepté"; exit 1; fi
grep -qi "disque" "$out/refus.txt" || { echo "message absent :"; cat "$out/refus.txt"; exit 1; }
if ls "$mnt" | grep -q '\.part$'; then echo "fichier partiel laissé"; exit 1; fi
# 2. Disque rempli en route par un autre programme : échec propre.
"$cli" get "$url" --connexions 2 --dossier "$mnt" > "$out/plein.txt" 2>&1 &
pid=$!
sleep 3
head -c 50331648 /dev/zero > "$mnt/lest" 2>/dev/null
if wait "$pid"; then echo "disque plein non vu"; exit 1; fi
grep -qi "disque" "$out/plein.txt" || { echo "message absent :"; cat "$out/plein.txt"; exit 1; }
# 3. Place libérée : reprise jusqu'au bout, fichier identique.
rm -f "$mnt/lest"
"$cli" get "$url" --connexions 2 --dossier "$mnt" > "$out/reprise.txt" 2>&1 || { echo "reprise en échec :"; cat "$out/reprise.txt"; exit 1; }
grep -Eq "repris à [1-9][0-9]* octets" "$out/reprise.txt" || { echo "pas de reprise :"; cat "$out/reprise.txt"; exit 1; }
cmp -s "$mnt/remplir.bin" "$expected" || { echo "fichier différent"; exit 1; }
echo OK
"#;

    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "campagne : tmpfs dans un espace de noms utilisateur (unshare -rm)"]
    async fn a_full_disk_is_refused_cleanly_then_overcome() {
        let usable = Command::new("unshare")
            .args(["-rm", "true"])
            .status()
            .is_ok_and(|status| status.success());
        assert!(
            usable,
            "unshare -rm indisponible (espaces de noms utilisateur désactivés)"
        );
        let server = FakeServer::start().await.unwrap();
        server.serve("/gros.bin", FileSpec::new(content(52 * MIB, 7)));
        let data = content(24 * MIB, 8);
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(1024 * 1024);
        server.serve("/remplir.bin", spec);
        let work = tempfile::tempdir().unwrap();
        let (mnt, out) = (work.path().join("disque"), work.path().join("sorties"));
        std::fs::create_dir_all(&mnt).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let expected = work.path().join("attendu.bin");
        std::fs::write(&expected, &data).unwrap();
        let (big, url) = (server.url("/gros.bin"), server.url("/remplir.bin"));
        let binary = env!("CARGO_BIN_EXE_tresse-cli");
        let output = tokio::task::spawn_blocking(move || {
            Command::new("unshare")
                .args(["-rm", "sh", "-c", DISK_SCRIPT, "sh"])
                .arg(&mnt)
                .arg(binary)
                .args([&big, &url])
                .arg(&expected)
                .arg(&out)
                .output()
                .unwrap()
        })
        .await
        .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.trim_end().ends_with("OK"),
            "{:?}\n{text}{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
