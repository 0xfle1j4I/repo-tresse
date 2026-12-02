//! Endurance (T8.5, 9.1) : la file réelle (moteur HTTP compris) télécharge en continu, par tours
//! de 200 fichiers servis avec des fautes au hasard (coupures, silence, `503`, débit lent, serveur
//! sans plages, taille inconnue, sans `ETag`). Vérifie à chaque tour : tout se termine, chaque
//! fichier est identique à sa source, rien ne reste sur le disque après retrait ; et sur la durée :
//! mémoire stable.
//!
//! Hors CI (`#[ignore]`). Avant une version : 24 heures,
//! `TRESSE_ENDURANCE_MINUTES=1440 cargo test -p tresse-service --release --test endurance --
//! --ignored --nocapture` ; `TRESSE_ENDURANCE_SEED` rejoue un tirage.

#[cfg(test)]
#[cfg(target_os = "linux")]
mod endurance {
    use std::collections::HashMap;
    use std::io::Write as _;
    use std::path::Path;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use bytes::Bytes;
    use tokio::sync::broadcast::error::RecvError;
    use tresse_api::{
        AddRequest, BackendEvent, DownloadId, DownloadStatus, IdRequest, RemoveFiles,
        RemoveRequest, StartMode, UpdateSettingsRequest,
    };
    use tresse_service::ServiceHandle;
    use tresse_service::queue::{Config, start};
    use tresse_testkit::{FakeServer, FileSpec};

    const FILES_PER_ROUND: usize = 200;

    /// Générateur pseudo-aléatoire (xorshift) : tirage rejouable par sa graine.
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, max: u64) -> u64 {
            self.next() % max.max(1)
        }
    }

    fn setting(name: &str) -> Option<u64> {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
    }

    /// Mémoire résidente du processus (service, moteur et faux serveur), en Kio.
    fn rss_kib() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))
            .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
            .unwrap()
    }

    /// Un fichier et sa faute : surtout des fichiers de 1 Kio à 1 Mio, parfois 4 Mio.
    fn file(random: &mut Random) -> (Bytes, FileSpec) {
        let size = if random.below(20) == 0 {
            4 * 1024 * 1024
        } else {
            1024 + usize::try_from(random.below(1024 * 1024)).unwrap()
        };
        let mut data = Vec::with_capacity(size + 8);
        while data.len() < size {
            data.extend_from_slice(&random.next().to_le_bytes());
        }
        data.truncate(size);
        let content = Bytes::from(data);
        let mut spec = FileSpec::new(content.clone());
        let at = random.below(size as u64);
        match random.below(40) {
            0..=4 => {
                spec.cut_after = Some(at);
                spec.cut_responses = 1 + usize::try_from(random.below(3)).unwrap();
            }
            5..=8 => spec.fail_first = vec![503; 1 + usize::try_from(random.below(2)).unwrap()],
            9..=12 => spec.bytes_per_second = Some(256 * 1024),
            13..=15 => spec.ranges = false,
            16..=18 => spec.content_length = false,
            19 => spec.stall_after = Some(at),
            20..=22 => spec.etag = None,
            _ => {}
        }
        (content, spec)
    }

    /// Attend que chaque téléchargement soit terminé ou en échec définitif (10 min au plus).
    async fn settle(
        service: &ServiceHandle,
        ids: &[DownloadId],
    ) -> HashMap<DownloadId, DownloadStatus> {
        let mut events = service.subscribe().await.unwrap().events;
        let deadline = Instant::now() + Duration::from_secs(600);
        loop {
            let mut statuses = HashMap::new();
            for id in ids {
                let snapshot = service.get(IdRequest { id: id.clone() }).await.unwrap();
                if matches!(
                    snapshot.status,
                    DownloadStatus::Completed | DownloadStatus::Failed
                ) {
                    statuses.insert(id.clone(), snapshot.status);
                }
            }
            if statuses.len() == ids.len() {
                return statuses;
            }
            assert!(
                Instant::now() < deadline,
                "{} téléchargements toujours en cours après 10 min",
                ids.len() - statuses.len()
            );
            // Réveil au prochain événement de fin, ou au plus tard dans 2 s.
            let _ = tokio::time::timeout(Duration::from_secs(2), async {
                loop {
                    match events.recv().await {
                        Ok(
                            BackendEvent::DownloadFinished { .. }
                            | BackendEvent::DownloadFailed { .. },
                        )
                        | Err(RecvError::Lagged(_) | RecvError::Closed) => return,
                        Ok(_) => {}
                    }
                }
            })
            .await;
        }
    }

    /// Un tour : 200 fichiers ajoutés, tous terminés et identiques à leur source, puis retirés sans
    /// rien laisser sur le disque.
    async fn one_round(
        service: &ServiceHandle,
        server: &FakeServer,
        save: &Path,
        random: &mut Random,
        round: u32,
    ) {
        server.forget_requests();
        let mut contents = HashMap::new();
        let mut ids = Vec::new();
        for index in 0..FILES_PER_ROUND {
            let path = format!("/f{index}.bin");
            let (content, spec) = file(random);
            server.serve(&path, spec);
            let added = service
                .add(AddRequest {
                    url: server.url(&path),
                    save_dir: Some(save.to_string_lossy().into_owned()),
                    file_name: None,
                    start_mode: StartMode::Now,
                })
                .await
                .unwrap();
            contents.insert(added.id.clone(), content);
            ids.push(added.id);
        }
        let statuses = settle(service, &ids).await;
        for id in &ids {
            let snapshot = service.get(IdRequest { id: id.clone() }).await.unwrap();
            assert_eq!(
                statuses.get(id),
                Some(&DownloadStatus::Completed),
                "tour {round} : {} en échec ({:?})",
                snapshot.display_name,
                snapshot.failure
            );
            let name = snapshot.file_name.unwrap();
            let written = std::fs::read(save.join(&name)).unwrap();
            assert!(
                written == contents[id],
                "tour {round} : {name} différent de sa source"
            );
            service
                .remove(RemoveRequest {
                    id: id.clone(),
                    files: RemoveFiles::DeleteCompleted,
                })
                .await
                .unwrap();
        }
        // Retraits faits hors de l'acteur : on laisse le temps aux suppressions.
        for _ in 0..100 {
            if std::fs::read_dir(save).unwrap().next().is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let left: Vec<_> = std::fs::read_dir(save)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        assert!(left.is_empty(), "tour {round} : restes {left:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore = "campagne d'endurance (TRESSE_ENDURANCE_MINUTES, 3 par défaut)"]
    async fn endurance_downloads_stay_identical_and_memory_stays_flat() {
        let minutes = setting("TRESSE_ENDURANCE_MINUTES").unwrap_or(3);
        let seed = setting("TRESSE_ENDURANCE_SEED").unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |d| d.as_secs())
        });
        let mut random = Random(seed | 1);
        let _ = writeln!(std::io::stderr(), "[*] graine {seed}, {minutes} min");

        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("fichiers");
        std::fs::create_dir_all(&save).unwrap();
        let (service, actor, _) = start(&Config {
            database: dir.path().join("tresse.db"),
            user_downloads: dir.path().join("Telechargements"),
            tools: None,
            idm_rea: None,
            temp: None,
        })
        .unwrap();
        let actor = tokio::spawn(actor);
        let mut settings = service.settings().await.unwrap();
        settings.max_concurrent_downloads = 10;
        settings.connections_per_download = 4;
        service
            .update_settings(UpdateSettingsRequest { settings })
            .await
            .unwrap();
        let server = FakeServer::start().await.unwrap();

        let end = Instant::now() + Duration::from_secs(minutes * 60);
        let mut memory = Vec::new();
        let mut round = 0_u32;
        while round == 0 || Instant::now() < end {
            round += 1;
            one_round(&service, &server, &save, &mut random, round).await;
            memory.push(rss_kib());
            let _ = writeln!(
                std::io::stderr(),
                "[+] tour {round} : {FILES_PER_ROUND} fichiers identiques, {} Mio résidents",
                memory.last().copied().unwrap_or_default() / 1024
            );
        }

        // Mémoire stable : après trois tours de mise en route, plus de croissance notable.
        if let Some(baseline) = memory.iter().take(3).max().copied()
            && memory.len() > 3
        {
            let last = memory.last().copied().unwrap_or_default();
            assert!(
                last <= baseline + baseline / 4 + 16 * 1024,
                "mémoire en hausse : {baseline} Kio puis {last} Kio ({memory:?})"
            );
        }
        service.shutdown().await.unwrap();
        actor.await.unwrap();
    }
}
