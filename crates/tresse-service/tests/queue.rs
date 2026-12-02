//! Service réel de bout en bout : file d'attente, moteur HTTP et base d'état, contre le faux
//! serveur local (temps réel).

#[cfg(test)]
mod queue {
    use std::path::Path;
    use std::time::Duration;

    use bytes::Bytes;
    use tresse_api::{
        AddRequest, BackendMode, DownloadSnapshot, DownloadStatus, FailureKind, IdRequest,
        RemoveFiles, RemoveRequest, StartMode,
    };
    use tresse_service::ServiceHandle;
    use tresse_service::queue::{Config, start};
    use tresse_testkit::{FakeServer, FileSpec};

    fn launch(dir: &Path) -> ServiceHandle {
        let (service, actor, report) = start(&Config {
            database: dir.join("tresse.db"),
            user_downloads: dir.join("Telechargements"),
            tools: None,
            idm_rea: None,
            temp: None,
        })
        .unwrap();
        assert_eq!(report.orphan_partials, Vec::<std::path::PathBuf>::new());
        tokio::spawn(actor);
        service
    }

    async fn add(service: &ServiceHandle, url: String) -> DownloadSnapshot {
        service
            .add(AddRequest {
                url,
                save_dir: None,
                file_name: None,
                start_mode: StartMode::Now,
            })
            .await
            .unwrap()
    }

    async fn settled(service: &ServiceHandle, id: &tresse_api::DownloadId) -> DownloadSnapshot {
        for _ in 0..600 {
            let snapshot = service.get(IdRequest { id: id.clone() }).await.unwrap();
            if matches!(
                snapshot.status,
                DownloadStatus::Completed | DownloadStatus::Failed
            ) {
                return snapshot;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("téléchargement jamais terminé");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_real_queue_downloads_sorts_and_reports_failures() {
        let server = FakeServer::start().await.unwrap();
        let data: Bytes = (0..3 * 1024 * 1024_u32)
            .map(|i| u8::try_from(i % 251).unwrap())
            .collect::<Vec<u8>>()
            .into();
        server.serve("/docs/manuel.pdf", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        let service = launch(dir.path());
        assert_eq!(service.info().await.unwrap().mode, BackendMode::Real);

        let added = add(&service, server.url("/docs/manuel.pdf")).await;
        let done = settled(&service, &added.id).await;
        assert_eq!(done.status, DownloadStatus::Completed, "{done:?}");
        assert_eq!(done.downloaded_bytes, 3 * 1024 * 1024);
        let path = Path::new(&done.save_dir).join("manuel.pdf");
        assert!(done.save_dir.ends_with("Documents"), "{}", done.save_dir);
        assert!(std::fs::read(&path).unwrap() == data, "contenu différent");

        let missing = add(&service, server.url("/absent.zip")).await;
        let failed = settled(&service, &missing.id).await;
        let failure = failed.failure.unwrap();
        assert_eq!(failure.kind, FailureKind::NotFound);
        assert!(failure.message.contains("404"), "{}", failure.message);

        service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_25_a_finished_file_deleted_outside_tresse_is_spotted() {
        let server = FakeServer::start().await.unwrap();
        server.serve("/a.zip", FileSpec::new(Bytes::from(vec![1_u8; 64 * 1024])));
        server.serve("/b.zip", FileSpec::new(Bytes::from(vec![2_u8; 64 * 1024])));
        let dir = tempfile::tempdir().unwrap();
        let service = launch(dir.path());
        let kept = settled(&service, &add(&service, server.url("/a.zip")).await.id).await;
        let gone = settled(&service, &add(&service, server.url("/b.zip")).await.id).await;
        assert_eq!(service.missing_files().await.unwrap().ids, Vec::new());

        // Supprimé à la main dans le gestionnaire de fichiers : repéré, l'autre non.
        std::fs::remove_file(Path::new(&gone.save_dir).join("b.zip")).unwrap();
        assert_eq!(
            service.missing_files().await.unwrap().ids,
            vec![gone.id.clone()]
        );

        // Retiré de la liste : plus rien à signaler, le fichier gardé est intact.
        service
            .remove(RemoveRequest {
                id: gone.id,
                files: RemoveFiles::Keep,
            })
            .await
            .unwrap();
        assert_eq!(service.missing_files().await.unwrap().ids, Vec::new());
        assert!(Path::new(&kept.save_dir).join("a.zip").is_file());

        service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn with_a_work_folder_the_destination_only_ever_sees_the_finished_file() {
        let server = FakeServer::start().await.unwrap();
        let data: Bytes = vec![9_u8; 2 * 1024 * 1024].into();
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(1024 * 1024);
        server.serve("/archive.zip", spec);
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join("temp");
        let (service, actor, _) = start(&Config {
            database: dir.path().join("tresse.db"),
            user_downloads: dir.path().join("Telechargements"),
            tools: None,
            idm_rea: None,
            temp: Some(temp.clone()),
        })
        .unwrap();
        tokio::spawn(actor);
        let added = add(&service, server.url("/archive.zip")).await;
        // Pendant le transfert : le fichier partiel est dans le dossier de travail (ADR-0017), la
        // destination ne contient encore rien.
        let mut seen_in_temp = false;
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let parts = std::fs::read_dir(&temp)
                .map_or(0, |entries| entries.filter_map(Result::ok).count());
            if parts > 0 {
                seen_in_temp = true;
                break;
            }
        }
        assert!(
            seen_in_temp,
            "aucun fichier partiel dans le dossier de travail"
        );
        let archives = dir.path().join("Telechargements/Tresse/Archives");
        let early = std::fs::read_dir(&archives).map_or(0, Iterator::count);
        assert_eq!(early, 0, "la destination voit le fichier partiel");
        let done = settled(&service, &added.id).await;
        assert_eq!(done.status, DownloadStatus::Completed, "{done:?}");
        assert_eq!(
            std::fs::read(archives.join("archive.zip")).unwrap(),
            data.as_ref()
        );
        assert_eq!(std::fs::read_dir(&archives).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(&temp).unwrap().count(), 0);
        service.shutdown().await.unwrap();
    }
}
