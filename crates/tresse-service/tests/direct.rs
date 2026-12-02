//! Téléchargement direct (`tresse-cli get`) avec base d'état, contre le faux serveur.

#[cfg(test)]
mod direct {
    use bytes::Bytes;
    use tresse_core::{ConnectionCount, HttpUrl, SaveDir, SpeedLimit};
    use tresse_service::direct::{GetRequest, get};
    use tresse_testkit::{FakeServer, FileSpec};

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_same_command_after_completion_downloads_nothing_again() {
        let server = FakeServer::start().await.unwrap();
        let data: Bytes = vec![7_u8; 3 * 1024 * 1024].into();
        server.serve("/fini.iso", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        let request = GetRequest {
            url: HttpUrl::parse(&server.url("/fini.iso")).unwrap(),
            dir: SaveDir::new(dir.path()).unwrap(),
            connections: ConnectionCount::new(4).unwrap(),
            limit: SpeedLimit::Unlimited,
            state: Some(dir.path().join(".tresse-etat.db")),
        };
        let first = get(request.clone(), |_| {}).await.unwrap();
        let asked = server.log().len();
        let again = get(request, |_| {}).await.unwrap();
        assert_eq!(again, first);
        assert_eq!(server.log().len(), asked, "rien ne doit être redemandé");
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with(".tresse-etat"))
            .collect();
        assert_eq!(names, ["fini.iso"]);
    }
}
