//! Canal local de bout en bout (Linux) : client authentifié de `tresse-ipc`, serveur du service,
//! file d'attente réelle et faux serveur HTTP.

#[cfg(test)]
#[cfg(unix)]
mod browser {
    use std::time::Duration;

    use bytes::Bytes;
    use tokio::sync::broadcast;
    use tresse_api::{BackendEvent, ConfirmRequest, DownloadStatus, IdRequest, ListRequest};
    use tresse_ipc::{BrowserReply, Endpoint, IpcError, Secret, connect};
    use tresse_service::ServiceHandle;
    use tresse_service::browser::{ServeError, serve_on};
    use tresse_service::queue::{Config, start};
    use tresse_testkit::{FakeServer, FileSpec};

    const SECRET: [u8; 32] = [5; 32];

    struct Bench {
        service: ServiceHandle,
        endpoint: Endpoint,
        _dir: tempfile::TempDir,
    }

    fn launch() -> Bench {
        let dir = tempfile::tempdir().unwrap();
        let (service, actor, _) = start(&Config {
            database: dir.path().join("tresse.db"),
            user_downloads: dir.path().join("Telechargements"),
            tools: None,
            idm_rea: None,
            temp: None,
        })
        .unwrap();
        tokio::spawn(actor);
        let endpoint = Endpoint::socket_at(dir.path().join("canal").join("canal.sock"));
        let server = serve_on(&endpoint, Secret::from_bytes(SECRET), service.clone()).unwrap();
        tokio::spawn(server);
        Bench {
            service,
            endpoint,
            _dir: dir,
        }
    }

    /// Envoie un message comme l'hôte natif (client bloquant, sur un fil à part).
    async fn send(
        endpoint: &Endpoint,
        secret: [u8; 32],
        json: &str,
    ) -> Result<BrowserReply, IpcError> {
        let (endpoint, json) = (endpoint.clone(), json.to_owned());
        tokio::task::spawn_blocking(move || {
            let mut connection = connect(
                &endpoint,
                &Secret::from_bytes(secret),
                Duration::from_secs(5),
            )?;
            let reply = connection.exchange(json.as_bytes())?;
            serde_json::from_slice(&reply).map_err(|_| IpcError::Malformed)
        })
        .await
        .unwrap()
    }

    async fn next(
        events: &mut broadcast::Receiver<BackendEvent>,
        wanted: impl Fn(&BackendEvent) -> bool,
    ) -> BackendEvent {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Ok(event) = events.recv().await
                    && wanted(&event)
                {
                    return event;
                }
            }
        })
        .await
        .expect("événement attendu")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_captured_file_carries_the_browser_context_to_the_server() {
        let bench = launch();
        let server = FakeServer::start().await.unwrap();
        server.serve(
            "/rapport.pdf",
            FileSpec::new(Bytes::from(vec![1_u8; 512 * 1024])),
        );
        let mut events = bench.service.subscribe().await.unwrap().events;
        let json = format!(
            r#"{{"type":"download","url":"{}","referrer":"https://exemple.org/page","cookies":"session=s3cr3t","userAgent":"Navigateur/9.0","fileName":"rapport.pdf"}}"#,
            server.url("/rapport.pdf")
        );
        assert_eq!(
            send(&bench.endpoint, SECRET, &json).await.unwrap(),
            BrowserReply::ok(true)
        );
        let captured = match next(&mut events, |e| {
            matches!(e, BackendEvent::CaptureRequested { .. })
        })
        .await
        {
            BackendEvent::CaptureRequested { download, source } => {
                assert_eq!(source.site_host.as_deref(), Some("exemple.org"));
                download
            }
            _ => unreachable!(),
        };
        bench
            .service
            .confirm(ConfirmRequest {
                id: captured.id.clone(),
                save_dir: None,
                file_name: None,
            })
            .await
            .unwrap();
        next(
            &mut events,
            |e| matches!(e, BackendEvent::DownloadFinished { id } if *id == captured.id),
        )
        .await;
        let done = bench
            .service
            .get(IdRequest { id: captured.id })
            .await
            .unwrap();
        assert_eq!(done.status, DownloadStatus::Completed);
        // BRW-05 : chaque requête rejoue le contexte du navigateur.
        let log = server.log();
        assert_ne!(log.len(), 0);
        for request in log {
            assert_eq!(request.cookie.as_deref(), Some("session=s3cr3t"));
            assert_eq!(request.user_agent.as_deref(), Some("Navigateur/9.0"));
            assert_eq!(request.referer.as_deref(), Some("https://exemple.org/page"));
        }
        bench.service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_22_every_browser_download_waits_for_confirmation() {
        let bench = launch();
        let mut events = bench.service.subscribe().await.unwrap().events;
        let json = r#"{"type":"download","url":"https://exemple.org/f.zip"}"#;
        assert!(send(&bench.endpoint, SECRET, json).await.unwrap().ok);
        next(&mut events, |e| {
            matches!(e, BackendEvent::CaptureRequested { .. })
        })
        .await;
        // Hors de la liste tant que la fenêtre de capture n'a pas répondu.
        let list = bench
            .service
            .list(ListRequest {
                filter: None,
                offset: None,
                limit: None,
            })
            .await
            .unwrap();
        assert_eq!(list.total, 0);
        bench.service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_10_a_client_without_the_secret_changes_nothing() {
        let bench = launch();
        let refused = send(
            &bench.endpoint,
            [6; 32],
            r#"{"type":"download","url":"https://exemple.org/f.zip"}"#,
        )
        .await;
        assert!(refused.is_err(), "{refused:?}");
        let list = bench
            .service
            .list(ListRequest {
                filter: None,
                offset: None,
                limit: None,
            })
            .await
            .unwrap();
        assert_eq!(list.total, 0);
        // Rien de ce client ne compte comme un contact du navigateur.
        let status = bench.service.browser_status().await.unwrap();
        assert_eq!(status.last_contact, None);
        assert_eq!(
            send(&bench.endpoint, SECRET, r#"{"type":"ping"}"#)
                .await
                .unwrap(),
            BrowserReply::ok(true)
        );
        // Un message valide est noté comme dernier contact.
        let status = bench.service.browser_status().await.unwrap();
        assert!(status.last_contact.is_some(), "{status:?}");
        bench.service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn videos_links_and_a_second_instance_open_their_windows() {
        let bench = launch();
        let mut events = bench.service.subscribe().await.unwrap().events;
        let media = r#"{"type":"media","url":"https://www.youtube.com/watch?v=x","pageTitle":"Titre","fileName":"Titre"}"#;
        assert!(send(&bench.endpoint, SECRET, media).await.unwrap().ok);
        match next(&mut events, |e| {
            matches!(e, BackendEvent::MediaRequested { .. })
        })
        .await
        {
            BackendEvent::MediaRequested {
                url,
                suggested_name,
                ..
            } => {
                assert_eq!(url, "https://www.youtube.com/watch?v=x");
                assert_eq!(suggested_name.as_deref(), Some("Titre"));
            }
            _ => unreachable!(),
        }
        let links = r#"{"type":"links","links":[{"url":"https://a.org/f.zip","text":"F"},{"url":"mailto:x@a.org"}],"pageTitle":"Index"}"#;
        assert!(send(&bench.endpoint, SECRET, links).await.unwrap().ok);
        match next(&mut events, |e| {
            matches!(e, BackendEvent::LinksRequested { .. })
        })
        .await
        {
            BackendEvent::LinksRequested { links, .. } => assert_eq!(links.len(), 1),
            _ => unreachable!(),
        }
        assert!(
            send(&bench.endpoint, SECRET, r#"{"type":"activate"}"#)
                .await
                .unwrap()
                .ok
        );
        next(&mut events, |e| {
            matches!(e, BackendEvent::ActivateRequested)
        })
        .await;
        // Message invalide : refusé avec une explication, sans détail interne.
        let refused = send(
            &bench.endpoint,
            SECRET,
            r#"{"type":"download","url":"file:///etc/passwd"}"#,
        )
        .await
        .unwrap();
        assert!(!refused.ok);
        assert_eq!(
            refused.error.as_deref(),
            Some("Seules les adresses http et https sont acceptées.")
        );
        bench.service.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn ui_08_a_second_server_never_takes_the_place_of_the_first() {
        let bench = launch();
        let second = serve_on(
            &bench.endpoint,
            Secret::from_bytes(SECRET),
            bench.service.clone(),
        );
        assert!(matches!(second, Err(ServeError::AlreadyRunning)));
        bench.service.shutdown().await.unwrap();
    }
}
