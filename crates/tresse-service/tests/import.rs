//! Migration depuis IDM-REA (plan, section 11 ; T9.5) : au premier démarrage, les téléchargements et
//! les réglages d'IDM-REA sont repris une seule fois, enregistrés, et résumés par `getInfo` ; les
//! cookies jamais ; le dossier d'IDM-REA n'est pas modifié.

#[cfg(test)]
mod import {
    use std::path::Path;

    use serde_json::json;
    use tresse_api::{DownloadStatus, ImportSummary, ListRequest};
    use tresse_service::ServiceHandle;
    use tresse_service::queue::{Config, start};

    fn launch(dir: &Path, idm_rea: &Path) -> (ServiceHandle, tokio::task::JoinHandle<()>) {
        let (service, actor, _) = start(&Config {
            database: dir.join("tresse.db"),
            user_downloads: dir.join("Telechargements"),
            tools: None,
            idm_rea: Some(idm_rea.to_path_buf()),
            temp: None,
        })
        .unwrap();
        (service, tokio::spawn(actor))
    }

    async fn stop(service: ServiceHandle, actor: tokio::task::JoinHandle<()>) {
        service.shutdown().await.unwrap();
        actor.await.unwrap();
    }

    /// Données d'IDM-REA : un téléchargement en cours (avec cookie), un terminé, des torrents.
    fn idm_rea_data(dir: &Path, files: &Path) {
        let entry = |id: &str, name: &str, status: &str| {
            json!({
                "Id": id,
                "Url": format!("https://exemple.org/fichiers/{name}"),
                "SaveDirectory": files.display().to_string(),
                "CreatedAt": "2026-11-30T14:05:00+01:00",
                "Headers": { "Cookie": "session=secrete" },
                "FileName": name,
                "TotalSize": 3000,
                "Status": status,
                "Kind": "File"
            })
        };
        let downloads = json!([
            entry(
                "11111111-1111-4111-8111-111111111111",
                "actif.iso",
                "Downloading"
            ),
            entry(
                "33333333-3333-4333-8333-333333333333",
                "fini.zip",
                "Completed"
            ),
        ]);
        std::fs::write(dir.join("downloads.json"), downloads.to_string()).unwrap();
        let settings = json!({ "MaxConcurrentDownloads": 5, "ConnectionsPerDownload": 12 });
        std::fs::write(dir.join("settings.json"), settings.to_string()).unwrap();
        std::fs::write(dir.join("torrents.json"), "[]").unwrap();
    }

    fn all() -> ListRequest {
        ListRequest {
            filter: None,
            offset: None,
            limit: Some(100),
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn idm_rea_data_is_taken_over_once_at_first_start() {
        let dir = tempfile::tempdir().unwrap();
        let idm = tempfile::tempdir().unwrap();
        let files = tempfile::tempdir().unwrap();
        idm_rea_data(idm.path(), files.path());
        let before = std::fs::read(idm.path().join("downloads.json")).unwrap();

        let (service, actor) = launch(dir.path(), idm.path());
        let info = service.info().await.unwrap();
        assert_eq!(
            info.import,
            Some(ImportSummary {
                downloads: 2,
                settings: true,
                renamed: 0,
                restarted: 0,
                cookies_dropped: 2,
                torrents_ignored: true,
                skipped: 0,
            })
        );
        let page = service.list(all()).await.unwrap();
        let mut statuses: Vec<DownloadStatus> = page.items.iter().map(|item| item.status).collect();
        statuses.sort_by_key(|status| format!("{status:?}"));
        // Le téléchargement en cours revient en pause : rien ne repart tout seul.
        assert_eq!(
            statuses,
            vec![DownloadStatus::Completed, DownloadStatus::Paused]
        );
        let settings = service.settings().await.unwrap();
        assert_eq!(
            (
                settings.max_concurrent_downloads,
                settings.connections_per_download
            ),
            (5, 12)
        );
        stop(service, actor).await;

        // Second démarrage : rien n'est repris une seconde fois, tout a été enregistré.
        let (service, actor) = launch(dir.path(), idm.path());
        assert_eq!(service.info().await.unwrap().import, None);
        assert_eq!(service.list(all()).await.unwrap().items.len(), 2);
        assert_eq!(
            service.settings().await.unwrap().connections_per_download,
            12
        );
        stop(service, actor).await;

        // Le dossier d'IDM-REA n'est pas modifié ; les cookies ne sont écrits nulle part.
        assert_eq!(
            std::fs::read(idm.path().join("downloads.json")).unwrap(),
            before
        );
        // Base et journal WAL compris.
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let path = entry.unwrap().path();
            if path.to_string_lossy().contains("tresse.db") {
                let bytes = std::fs::read(&path).unwrap();
                assert!(
                    !bytes.windows(7).any(|window| window == b"secrete"),
                    "{path:?}"
                );
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn nothing_is_taken_over_without_idm_rea_or_after_the_first_start() {
        let dir = tempfile::tempdir().unwrap();
        let absent = dir.path().join("DownloadManager");
        let (service, actor) = launch(dir.path(), &absent);
        assert_eq!(service.info().await.unwrap().import, None);
        stop(service, actor).await;

        // IDM-REA apparaît après le premier démarrage : la base existe déjà, rien n'est repris.
        let files = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(&absent).unwrap();
        idm_rea_data(&absent, files.path());
        let (service, actor) = launch(dir.path(), &absent);
        assert_eq!(service.info().await.unwrap().import, None);
        assert_eq!(service.list(all()).await.unwrap().items, Vec::new());
        stop(service, actor).await;
    }
}
