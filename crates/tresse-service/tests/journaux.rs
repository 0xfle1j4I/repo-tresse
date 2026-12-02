//! NEW-14 : les journaux ne contiennent ni cookies, ni en-tête Authorization, ni identifiants, ni
//! paramètres d'adresse ; les adresses y sont épurées (`schéma://hôte/chemin`, 6.8).
//!
//! Seul test de ce binaire : un abonné global capte tout ce que Tresse écrit, à tous les niveaux
//! (ses dépendances au niveau livré, les avertissements), pendant une capture complète par le canal
//! local puis un échec.

#[cfg(test)]
#[cfg(unix)]
mod journaux {
    use std::io::Write;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use bytes::Bytes;
    use tokio::sync::broadcast;
    use tresse_api::{BackendEvent, ConfirmRequest, DownloadStatus, IdRequest};
    use tresse_ipc::{BrowserReply, Endpoint, Secret, connect};
    use tresse_service::browser::serve_on;
    use tresse_service::queue::{Config, start};
    use tresse_testkit::{FakeServer, FileSpec};

    const SECRET: [u8; 32] = [9; 32];

    /// Tout ce que l'abonné écrit.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    async fn send(endpoint: &Endpoint, json: String) -> BrowserReply {
        let endpoint = endpoint.clone();
        tokio::task::spawn_blocking(move || {
            let mut connection = connect(
                &endpoint,
                &Secret::from_bytes(SECRET),
                Duration::from_secs(5),
            )
            .unwrap();
            serde_json::from_slice(&connection.exchange(json.as_bytes()).unwrap()).unwrap()
        })
        .await
        .unwrap()
    }

    async fn next(
        events: &mut broadcast::Receiver<BackendEvent>,
        wanted: impl Fn(&BackendEvent) -> bool,
    ) -> BackendEvent {
        tokio::time::timeout(Duration::from_secs(20), async {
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

    /// Capture confirmée, puis attente de sa fin (terminée ou échouée).
    async fn capture_and_confirm(
        service: &tresse_service::ServiceHandle,
        endpoint: &Endpoint,
        events: &mut broadcast::Receiver<BackendEvent>,
        json: String,
    ) {
        assert_eq!(send(endpoint, json).await, BrowserReply::ok(true));
        let BackendEvent::CaptureRequested { download, .. } = next(events, |e| {
            matches!(e, BackendEvent::CaptureRequested { .. })
        })
        .await
        else {
            unreachable!()
        };
        service
            .confirm(ConfirmRequest {
                id: download.id.clone(),
                save_dir: None,
                file_name: None,
            })
            .await
            .unwrap();
        // Fin lue dans l'état du service : le canal d'événements peut en perdre quand il déborde
        // (progression), l'événement de fin avec.
        for _ in 0..400 {
            let snapshot = service
                .get(IdRequest {
                    id: download.id.clone(),
                })
                .await
                .unwrap();
            if matches!(
                snapshot.status,
                DownloadStatus::Completed | DownloadStatus::Failed
            ) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("téléchargement jamais fini");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_14_logs_never_hold_cookies_credentials_or_parameters() {
        let capture = Capture::default();
        let writer = capture.clone();
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .with_env_filter(tracing_subscriber::EnvFilter::new(
                "warn,tresse_service=trace,tresse_engine=trace,tresse_media=trace,\
                 tresse_store=trace,tresse_ipc=trace",
            ))
            .try_init()
            .unwrap();

        let dir = tempfile::tempdir().unwrap();
        let (service, actor, _) = start(&Config {
            database: dir.path().join("tresse.db"),
            user_downloads: dir.path().join("Telechargements"),
            tools: None,
            idm_rea: None,
            temp: None,
        })
        .unwrap();
        let actor = tokio::spawn(actor);
        let endpoint = Endpoint::socket_at(dir.path().join("canal").join("canal.sock"));
        let server_task =
            tokio::spawn(serve_on(&endpoint, Secret::from_bytes(SECRET), service.clone()).unwrap());
        let server = FakeServer::start().await.unwrap();
        server.serve(
            "/rapport.pdf",
            FileSpec::new(Bytes::from(vec![1_u8; 256 * 1024])),
        );
        let clean = server.url("/rapport.pdf");
        // Identifiants dans l'adresse (envoyés en Authorization), paramètres, cookies, page
        // d'origine avec paramètres.
        let with_secrets = format!(
            "{}?jeton=SECRET-JETON",
            clean.replacen("http://", "http://moi:SECRET-MDP@", 1)
        );
        let mut events = service.subscribe().await.unwrap().events;
        for url in [
            with_secrets,
            format!("{}?jeton=SECRET-AUTRE", server.url("/absent.zip")),
        ] {
            let json = format!(
                r#"{{"type":"download","url":"{url}","referrer":"https://exemple.org/page?suivi=SECRET-PAGE","cookies":"session=SECRET-COOKIE","userAgent":"Navigateur/9.0"}}"#
            );
            capture_and_confirm(&service, &endpoint, &mut events, json).await;
        }
        // Les requêtes portaient bien les secrets (sinon le test ne prouverait rien).
        assert!(
            server
                .log()
                .iter()
                .any(|request| request.cookie.as_deref() == Some("session=SECRET-COOKIE"))
        );
        service.shutdown().await.unwrap();
        actor.await.unwrap();
        server_task.abort();

        let text = String::from_utf8(
            capture
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        )
        .unwrap();
        // Témoins : les événements et l'adresse épurée sont bien journalisés.
        for expected in [
            "service démarré",
            "canal local : demande reçue",
            "téléchargement lancé",
            "téléchargement terminé",
            "échec du téléchargement",
            "service arrêté",
            clean.as_str(),
        ] {
            assert!(text.contains(expected), "{expected:?} absent :\n{text}");
        }
        for secret in [
            "SECRET",
            "moi:",
            "jeton",
            "suivi=",
            "session=",
            "Cookie",
            "cookie:",
            "Authorization",
            "authorization",
            "Basic ",
        ] {
            assert!(
                !text.contains(secret),
                "{secret:?} dans les journaux :\n{text}"
            );
        }
    }
}
