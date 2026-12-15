//! Moteur contre le faux serveur : un test par comportement du catalogue (phase 2).

#[cfg(test)]
mod download {
    use std::path::Path;
    use std::time::Duration;

    use bytes::Bytes;
    use tokio::sync::mpsc;
    use tokio_util::sync::CancellationToken;
    use tresse_core::{
        ByteCount, ConnectionCount, DownloadId, ErrorKind, HttpUrl, RangeSupport, SaveDir,
        SegmentPlan,
    };
    use tresse_engine::{
        ClientConfig, Engine, EngineError, EngineOptions, Finished, Job, OriginNote, ProxyChoice,
        RequestContext, Resume, Secret, SyncPolicy, Update,
    };
    use tresse_testkit::{FakeServer, FileSpec};

    const MIB: usize = 1024 * 1024;

    /// Contenu reconnaissable : chaque octet dépend de sa position.
    fn content(len: usize) -> Bytes {
        (0..len)
            .map(|i| u8::try_from((i * 31 + i / 251) % 251).unwrap())
            .collect::<Vec<u8>>()
            .into()
    }

    fn engine() -> Engine {
        let config = ClientConfig {
            proxy: ProxyChoice::Direct,
            read_timeout: Duration::from_secs(2),
            ..ClientConfig::default()
        };
        let options = EngineOptions {
            retry_base: Duration::from_millis(20),
            max_failures: 8,
            sync: SyncPolicy {
                every: Duration::from_millis(50),
                bytes: MIB as u64,
            },
            queue: 16,
        };
        Engine::new(&config, tresse_core::SpeedLimit::Unlimited, options).unwrap()
    }

    fn id(n: u128) -> DownloadId {
        DownloadId::from_uuid(uuid::Uuid::from_u128(
            0xabcd_0000_0000_4000_8000_0000_0000_0000 + n,
        ))
        .unwrap()
    }

    fn job(url: &str, dir: &Path, connections: u8) -> Job {
        Job {
            id: id(1),
            request: RequestContext::new(HttpUrl::parse(url).unwrap()),
            save_dir: SaveDir::new(dir).unwrap(),
            work_dir: None,
            file_name: None,
            connections: ConnectionCount::new(connections).unwrap(),
            resume: None,
            origin: OriginNote::default(),
        }
    }

    async fn run(engine: &Engine, job: Job) -> (Result<Finished, EngineError>, Vec<Update>) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let result = tokio::time::timeout(Duration::from_secs(60), engine.run(job, &tx, &cancel))
            .await
            .expect("téléchargement bloqué");
        drop(tx);
        let mut updates = Vec::new();
        while let Some(update) = rx.recv().await {
            updates.push(update);
        }
        (result, updates)
    }

    fn range_starts(server: &FakeServer, path: &str) -> Vec<u64> {
        server
            .log()
            .into_iter()
            .filter(|logged| logged.path == path)
            .filter_map(|logged| logged.range)
            .filter_map(|range| {
                range
                    .strip_prefix("bytes=")?
                    .split('-')
                    .next()?
                    .parse()
                    .ok()
            })
            .collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_01_downloads_file_over_several_connections() {
        let server = FakeServer::start().await.unwrap();
        let data = content(5 * MIB + 123);
        server.serve("/debian.iso", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        let (result, updates) =
            run(&engine(), job(&server.url("/debian.iso"), dir.path(), 4)).await;
        let finished = result.unwrap();
        assert_eq!(finished.file_name.as_str(), "debian.iso");
        assert_eq!(finished.size, ByteCount::new(data.len() as u64));
        assert_eq!(std::fs::read(&finished.path).unwrap(), data);
        // Plusieurs plages demandées, partiel renommé, progression durable publiée.
        assert!(range_starts(&server, "/debian.iso").len() >= 5);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(updates.iter().any(|u| matches!(u, Update::Progress { .. })));
    }

    /// L'attribut posé sur le fichier partiel suit le renommage final ; l'adresse est épurée.
    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_07_the_origin_is_noted_on_the_final_file_only_when_asked() {
        use tresse_engine::{ORIGIN_ATTRIBUTE, REFERRER_ATTRIBUTE};

        let server = FakeServer::start().await.unwrap();
        server.serve("/notes.pdf", FileSpec::new(content(MIB)));
        let dir = tempfile::tempdir().unwrap();
        let url = server.url("/notes.pdf");
        let mut asked = job(&format!("{url}?jeton=secret"), dir.path(), 2);
        asked.origin = OriginNote::WithAttributes;
        asked.request.referer = Some(HttpUrl::parse("https://exemple.org/page?id=7").unwrap());
        let noted = run(&engine(), asked).await.0.unwrap();
        let mut plain = job(&url, dir.path(), 2);
        plain.id = id(2);
        let quiet = run(&engine(), plain).await.0.unwrap();

        assert_ne!(noted.path, quiet.path);
        assert_eq!(
            xattr::get(&noted.path, ORIGIN_ATTRIBUTE)
                .unwrap()
                .as_deref(),
            Some(url.as_bytes())
        );
        assert_eq!(
            xattr::get(&noted.path, REFERRER_ATTRIBUTE)
                .unwrap()
                .as_deref(),
            Some(&b"https://exemple.org/page"[..])
        );
        assert_eq!(xattr::get(&quiet.path, ORIGIN_ATTRIBUTE).unwrap(), None);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_24_segmented_connections_are_distinct_tcp_connections() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(4 * MIB));
        spec.bytes_per_second = Some(4 * MIB as u64);
        server.serve("/f.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/f.bin"), dir.path(), 4)).await;
        result.unwrap();
        // La sonde, puis quatre connexions simultanées (HTTP/1.1 : une connexion TCP chacune).
        assert!(server.connections() >= 4, "{}", server.connections());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_29_a_small_document_is_read_whole_and_bounded() {
        let server = FakeServer::start().await.unwrap();
        server.serve("/versions.json", FileSpec::new(content(3000)));
        let engine = engine();
        let at = |path: &str| RequestContext::new(HttpUrl::parse(&server.url(path)).unwrap());
        let body = engine
            .fetch_document(&at("/versions.json"), 4096)
            .await
            .unwrap();
        assert_eq!(body, content(3000));
        assert!(matches!(
            engine.fetch_document(&at("/versions.json"), 2999).await,
            Err(EngineError::TooLarge)
        ));
        assert!(matches!(
            engine.fetch_document(&at("/absent.json"), 4096).await,
            Err(EngineError::Http { status: 404 })
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_probe_connection_is_reused_by_the_transfer() {
        // B-05 : le corps d'un octet de la sonde est lu, la connexion retourne au pool.
        let server = FakeServer::start().await.unwrap();
        server.serve("/petit.bin", FileSpec::new(content(100 * 1024)));
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/petit.bin"), dir.path(), 1)).await;
        result.unwrap();
        assert_eq!(server.connections(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_02_falls_back_to_a_single_connection_without_range_support() {
        let server = FakeServer::start().await.unwrap();
        let data = content(3 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.ranges = false;
        server.serve("/sans-plage.zip", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(
            &engine(),
            job(&server.url("/sans-plage.zip"), dir.path(), 8),
        )
        .await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        // La sonde, puis une seule requête complète.
        assert_eq!(server.requests("/sans-plage.zip"), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_03_handles_unknown_content_length() {
        let server = FakeServer::start().await.unwrap();
        let data = content(MIB + 7);
        let mut spec = FileSpec::new(data.clone());
        spec.ranges = false;
        spec.content_length = false;
        server.serve("/flux", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, updates) = run(&engine(), job(&server.url("/flux"), dir.path(), 4)).await;
        let finished = result.unwrap();
        assert_eq!(std::fs::read(&finished.path).unwrap(), data);
        assert!(updates.iter().any(|u| matches!(
            u,
            Update::Started { remote, .. } if remote.size.is_none()
        )));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_04_retries_dropped_connections_without_losing_progress() {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.cut_after = Some(300 * 1024);
        spec.cut_responses = 4;
        server.serve("/coupe.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/coupe.bin"), dir.path(), 2)).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        // Les reprises demandent la suite, pas le début du segment.
        let starts = range_starts(&server, "/coupe.bin");
        assert!(
            starts.iter().any(|start| start % (1024 * 1024) != 0),
            "{starts:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_file_renamed_just_before_a_crash_is_not_downloaded_again() {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        server.serve("/fini.bin", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        // État laissé par un arrêt brutal entre le renommage final et l'enregistrement de la fin.
        std::fs::write(dir.path().join("fini.bin"), &data).unwrap();
        let mut again = job(&server.url("/fini.bin"), dir.path(), 4);
        again.resume = Some(Resume {
            plan: Some(
                SegmentPlan::initial(
                    ByteCount::new(data.len() as u64),
                    ConnectionCount::new(4).unwrap(),
                    RangeSupport::Supported,
                )
                .unwrap(),
            ),
            received: ByteCount::ZERO,
            validator: None,
            partial_file: dir.path().join("fini.bin.0000000000000001.part"),
        });
        let (result, _) = run(&engine(), again).await;
        let finished = result.unwrap();
        assert_eq!(finished.path, dir.path().join("fini.bin"));
        assert_eq!(server.log().len(), 0, "rien ne doit être redemandé");
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert_eq!(names.len(), 1, "aucun doublon");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_05_pause_then_resume_continues_where_it_stopped() {
        let server = FakeServer::start().await.unwrap();
        let data = content(3 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(MIB as u64);
        server.serve("/lent.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let engine = engine();
        let first = job(&server.url("/lent.bin"), dir.path(), 2);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let pause = cancel.clone();
        let runner = {
            let engine = engine.clone();
            let first = first.clone();
            tokio::spawn(async move { engine.run(first, &tx, &cancel).await })
        };
        let mut partial = None;
        let mut validator = None;
        let mut plan = None;
        while let Some(update) = rx.recv().await {
            match update {
                Update::Started {
                    remote,
                    partial_file,
                    ..
                } => {
                    partial = Some(partial_file);
                    validator = remote.validator;
                }
                Update::Progress {
                    plan: Some(current),
                    ..
                } => {
                    let done = current.downloaded();
                    plan = Some(current);
                    if done.get() > 0 {
                        pause.cancel();
                    }
                }
                Update::Progress { .. } | Update::Live { .. } => {}
            }
        }
        assert!(matches!(runner.await.unwrap(), Err(EngineError::Cancelled)));
        let plan = plan.expect("progression publiée");
        let saved = plan.downloaded();
        assert!(saved.get() > 0 && saved.get() < data.len() as u64);

        let mut second = first;
        second.resume = Some(Resume {
            plan: Some(plan),
            received: ByteCount::ZERO,
            validator,
            partial_file: partial.unwrap(),
        });
        let before = server.log().len();
        let (result, _) = run(&engine, second).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        // La reprise ne redemande pas le début.
        let resumed: Vec<u64> = server.log()[before..]
            .iter()
            .filter_map(|l| l.range.clone())
            .filter_map(|r| r.strip_prefix("bytes=")?.split('-').next()?.parse().ok())
            .filter(|&start| start != 0)
            .collect();
        assert_ne!(resumed.len(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_06_free_connection_takes_over_half_of_a_slow_segment() {
        let server = FakeServer::start().await.unwrap();
        // 1,5 Mio : un seul segment au départ (tranches de 1 Mio) ; les autres connexions coupent.
        let data = content(MIB + MIB / 2);
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(MIB as u64);
        server.serve("/une-tranche.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(
            &engine(),
            job(&server.url("/une-tranche.bin"), dir.path(), 4),
        )
        .await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        let starts = range_starts(&server, "/une-tranche.bin");
        assert!(starts.iter().filter(|&&s| s > 0).count() >= 1, "{starts:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_07_uses_file_name_from_content_disposition_and_never_overwrites() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(1000));
        spec.content_disposition = Some("attachment; filename=\"rapport.pdf\"".to_owned());
        server.serve("/download.php", spec);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("rapport.pdf"), b"ancien").unwrap();
        let (result, _) = run(&engine(), job(&server.url("/download.php"), dir.path(), 2)).await;
        let finished = result.unwrap();
        assert_eq!(finished.file_name.as_str(), "rapport (1).pdf");
        assert_eq!(
            std::fs::read(dir.path().join("rapport.pdf")).unwrap(),
            b"ancien"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_08_refuses_to_save_a_web_page_as_a_file() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new("<!doctype html><title>Connexion</title>");
        spec.content_type = "text/html; charset=utf-8".to_owned();
        server.serve("/fichier.zip", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/fichier.zip"), dir.path(), 2)).await;
        assert!(matches!(result, Err(EngineError::WebPage)));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_09_downloads_html_offered_as_attachment() {
        let server = FakeServer::start().await.unwrap();
        let page = Bytes::from_static(b"<!doctype html><p>Page gardee</p>");
        let mut spec = FileSpec::new(page.clone());
        spec.content_type = "text/html".to_owned();
        spec.content_disposition = Some("attachment; filename=page.html".to_owned());
        server.serve("/export", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/export"), dir.path(), 2)).await;
        let finished = result.unwrap();
        assert_eq!(finished.file_name.as_str(), "page.html");
        assert_eq!(std::fs::read(finished.path).unwrap(), page);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_partial_file_lives_in_the_work_folder_and_only_the_result_reaches_the_destination()
    {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.bytes_per_second = Some(4 * MIB as u64);
        server.serve("/travail.bin", spec);
        let destination = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let mut job = job(&server.url("/travail.bin"), destination.path(), 2);
        job.work_dir = Some(SaveDir::new(work.path()).unwrap());
        let (result, updates) = run(&engine(), job).await;
        let finished = result.unwrap();
        // Le fichier partiel est né dans le dossier de travail (ADR-0017).
        let partial = updates
            .iter()
            .find_map(|update| match update {
                Update::Started { partial_file, .. } => Some(partial_file.clone()),
                Update::Live { .. } | Update::Progress { .. } => None,
            })
            .unwrap();
        assert_eq!(partial.parent(), Some(work.path()));
        // Seul le fichier terminé est dans la destination ; plus rien dans le dossier de travail.
        assert_eq!(finished.path.parent(), Some(destination.path()));
        assert_eq!(std::fs::read(&finished.path).unwrap(), data);
        assert_eq!(std::fs::read_dir(work.path()).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(destination.path()).unwrap().count(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_10_downloads_empty_file() {
        let server = FakeServer::start().await.unwrap();
        server.serve("/vide.txt", FileSpec::new(Bytes::new()));
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/vide.txt"), dir.path(), 4)).await;
        let finished = result.unwrap();
        assert_eq!(finished.size, ByteCount::ZERO);
        assert_eq!(std::fs::read(finished.path).unwrap(), b"");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_11_missing_file_fails_without_retrying() {
        let server = FakeServer::start().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/absent.iso"), dir.path(), 4)).await;
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::Http { status: 404 }));
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert_eq!(server.requests("/absent.iso"), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_01_server_limiting_connections_does_not_stop_the_download() {
        let server = FakeServer::start().await.unwrap();
        let data = content(4 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.max_connections = Some(2);
        spec.bytes_per_second = Some(4 * MIB as u64);
        server.serve("/limite.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/limite.bin"), dir.path(), 4)).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_01_a_connection_refused_alone_retries_with_backoff_then_gives_up() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(MIB));
        // La sonde passe, puis chaque plage est refusée (503), plus souvent que permis.
        spec.fail_first = std::iter::once(0)
            .chain(std::iter::repeat_n(503, 20))
            .collect();
        server.serve("/sature.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let started = std::time::Instant::now();
        let (result, _) = run(&engine(), job(&server.url("/sature.bin"), dir.path(), 1)).await;
        let elapsed = started.elapsed();
        let error = result.unwrap_err();
        assert!(
            matches!(error, EngineError::Http { status: 503 }),
            "{error:?}"
        );
        // Sonde + 8 tentatives (max_failures), séparées de 20, 40, 80... 1 280 ms (2,54 s en tout).
        assert_eq!(server.requests("/sature.bin"), 1 + 8);
        assert!(elapsed >= Duration::from_millis(2_500), "{elapsed:?}");
        assert!(elapsed < Duration::from_millis(4_500), "{elapsed:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn server_errors_are_retried_with_a_growing_wait_then_reported() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(MIB));
        spec.fail_first = std::iter::once(0)
            .chain(std::iter::repeat_n(500, 20))
            .collect();
        server.serve("/panne.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let started = std::time::Instant::now();
        let (result, _) = run(&engine(), job(&server.url("/panne.bin"), dir.path(), 1)).await;
        let error = result.unwrap_err();
        assert!(
            matches!(error, EngineError::Http { status: 500 }),
            "{error:?}"
        );
        assert_eq!(server.requests("/panne.bin"), 1 + 8);
        // Attentes de 20, 40, 80, 160 ms puis 240 ms (plafond de 12 fois la base) : 1,02 s.
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(1_000), "{elapsed:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_refused_probe_of_a_non_empty_file_is_an_error_not_an_empty_file() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(1000));
        // 416 sans "Content-Range: bytes */0" : ce n'est pas un fichier vide.
        spec.fail_first = vec![416];
        server.serve("/refus.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/refus.bin"), dir.path(), 1)).await;
        let error = result.unwrap_err();
        assert!(
            matches!(error, EngineError::Http { status: 416 }),
            "{error:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn eng_04_server_errors_and_refusals_are_retried_until_the_file_is_complete() {
        let server = FakeServer::start().await.unwrap();
        let data = content(MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.fail_first = vec![0, 500, 503, 502, 429];
        server.serve("/instable.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/instable.bin"), dir.path(), 1)).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        assert_eq!(server.requests("/instable.bin"), 1 + 4 + 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_01_slow_connections_beyond_the_server_limit_wait_for_the_others() {
        let server = FakeServer::start().await.unwrap();
        let data = content(4 * MIB);
        let mut spec = FileSpec::new(data.clone());
        // Plus long que toutes les tentatives d'une connexion refusée (environ 1 s) : les connexions
        // en trop doivent s'effacer devant celles qui avancent, pas échouer.
        spec.max_connections = Some(2);
        spec.bytes_per_second = Some(MIB as u64 / 2);
        server.serve("/limite-lent.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(
            &engine(),
            job(&server.url("/limite-lent.bin"), dir.path(), 4),
        )
        .await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_segment_missing_only_its_last_byte_still_fetches_it() {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        server.serve("/presque.bin", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        let partial = dir.path().join("presque.bin.abcd0001.part");
        let mut written = data[..MIB - 1].to_vec();
        written.resize(data.len(), 0);
        std::fs::write(&partial, &written).unwrap();
        let mib = MIB as u64;
        let plan = tresse_core::SegmentPlan::new(
            ByteCount::new(data.len() as u64),
            vec![
                tresse_core::Segment::with_downloaded(
                    tresse_core::ByteRange::new(0, mib - 1).unwrap(),
                    ByteCount::new(mib - 1),
                )
                .unwrap(),
                tresse_core::Segment::with_downloaded(
                    tresse_core::ByteRange::new(mib, data.len() as u64 - 1).unwrap(),
                    ByteCount::new(mib),
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let mut resumed = job(&server.url("/presque.bin"), dir.path(), 2);
        // Seul l'octet mib - 1 manque (le second segment est complet).
        written[MIB..].copy_from_slice(&data[MIB..]);
        std::fs::write(&partial, &written).unwrap();
        resumed.resume = Some(Resume {
            plan: Some(plan),
            received: ByteCount::ZERO,
            validator: Some("\"tresse-v1\"".to_owned()),
            partial_file: partial,
        });
        let (result, _) = run(&engine(), resumed).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        assert!(server.log().iter().any(|request| {
            request.range.as_deref() == Some(&format!("bytes={}-{}", mib - 1, mib - 1))
        }));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_02_server_refusing_to_resume_keeps_the_progress() {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        server.serve("/reprise.bin", FileSpec::new(data.clone()));
        let dir = tempfile::tempdir().unwrap();
        let partial = dir.path().join("reprise.bin.abcd0000.part");
        std::fs::write(&partial, &data[..MIB]).unwrap();
        // Plan enregistré : le premier Mio est déjà là.
        let plan = tresse_core::SegmentPlan::new(
            ByteCount::new(data.len() as u64),
            vec![
                tresse_core::Segment::with_downloaded(
                    tresse_core::ByteRange::new(0, MIB as u64 - 1).unwrap(),
                    ByteCount::new(MIB as u64),
                )
                .unwrap(),
                tresse_core::Segment::new(
                    tresse_core::ByteRange::new(MIB as u64, data.len() as u64 - 1).unwrap(),
                ),
            ],
        )
        .unwrap();
        let mut resumed = job(&server.url("/reprise.bin"), dir.path(), 2);
        resumed.resume = Some(Resume {
            plan: Some(plan),
            received: ByteCount::ZERO,
            validator: Some("\"tresse-v1\"".to_owned()),
            partial_file: partial.clone(),
        });
        // Le serveur refuse momentanément les plages.
        let mut refusing = FileSpec::new(data.clone());
        refusing.ranges = false;
        server.serve("/reprise.bin", refusing);
        let (result, _) = run(&engine(), resumed.clone()).await;
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::ResumeRefused));
        assert!(error.kind().is_transient());
        assert_eq!(
            std::fs::read(&partial).unwrap(),
            &data[..MIB],
            "progression gardée"
        );
        // Il les accepte de nouveau : la reprise finit le fichier sans redemander le premier Mio.
        server.serve("/reprise.bin", FileSpec::new(data.clone()));
        server.forget_requests();
        let (result, _) = run(&engine(), resumed).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        let log = server.log();
        let starts: Vec<u64> = log
            .iter()
            .filter_map(|request| request.range.as_deref())
            .filter(|range| *range != "bytes=0-0")
            .filter_map(|range| {
                range
                    .strip_prefix("bytes=")?
                    .split('-')
                    .next()?
                    .parse()
                    .ok()
            })
            .collect();
        assert!(
            !starts.is_empty() && starts.iter().all(|start| *start >= MIB as u64),
            "{starts:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_03_error_page_instead_of_the_file_means_an_expired_link() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(2 * MIB));
        // La sonde réussit, puis le serveur renvoie une page de connexion.
        spec.html_after = Some(1);
        server.serve("/expire.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/expire.bin"), dir.path(), 2)).await;
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::ExpiredLink), "{error:?}");
        assert_eq!(error.kind(), ErrorKind::Forbidden);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn rel_03_without_ranges_an_error_page_is_refused_but_a_wanted_page_is_kept() {
        let server = FakeServer::start().await.unwrap();
        // Une seule connexion (serveur sans plages) : même contrôle que le segmenté.
        let mut spec = FileSpec::new(content(2 * MIB));
        spec.ranges = false;
        spec.html_after = Some(1);
        server.serve("/expire.bin", spec);
        let page = Bytes::from_static(b"<!doctype html><p>Page gardee</p>");
        let mut wanted = FileSpec::new(page.clone());
        wanted.ranges = false;
        wanted.content_type = "text/html".to_owned();
        wanted.content_disposition = Some("attachment; filename=page.html".to_owned());
        server.serve("/page", wanted);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/expire.bin"), dir.path(), 1)).await;
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::ExpiredLink), "{error:?}");
        let (result, _) = run(&engine(), job(&server.url("/page"), dir.path(), 1)).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), page);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn live_progress_without_ranges_is_sent_at_most_four_times_a_second() {
        let server = FakeServer::start().await.unwrap();
        let data = content(2 * MIB);
        let mut spec = FileSpec::new(data.clone());
        spec.ranges = false;
        spec.bytes_per_second = Some(MIB as u64);
        server.serve("/lent.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let started = std::time::Instant::now();
        let (result, updates) = run(&engine(), job(&server.url("/lent.bin"), dir.path(), 1)).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), data);
        // Sans plages, la taille vient de Content-Length.
        assert!(updates.iter().any(|update| matches!(
            update,
            Update::Started { remote, .. } if remote.size == Some(ByteCount::new(data.len() as u64))
        )));
        let live: Vec<u64> = updates
            .iter()
            .filter_map(|update| match update {
                Update::Live { received } => Some(received.get()),
                Update::Started { .. } | Update::Progress { .. } => None,
            })
            .collect();
        // Une toutes les 250 ms au plus, et des valeurs qui avancent dans les bornes du fichier.
        let most = started.elapsed().as_millis() / 250 + 1;
        assert!(
            !live.is_empty() && live.len() as u128 <= most,
            "{} pour {most}",
            live.len()
        );
        assert!(live.windows(2).all(|pair| pair[0] <= pair[1]), "{live:?}");
        assert!(live.iter().all(|received| *received <= data.len() as u64));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn brw_02_cookies_follow_a_redirect_on_the_same_site() {
        let server = FakeServer::start().await.unwrap();
        server.redirect("/telecharger", 302, "/vrai.bin");
        server.serve("/vrai.bin", FileSpec::new(content(1000)));
        let dir = tempfile::tempdir().unwrap();
        let mut same = job(&server.url("/telecharger"), dir.path(), 1);
        same.request.cookie = Some(Secret::new("session=abc"));
        let (result, _) = run(&engine(), same).await;
        result.unwrap();
        assert!(
            server
                .log()
                .iter()
                .filter(|l| l.path == "/vrai.bin")
                .all(|l| l.cookie.as_deref() == Some("session=abc"))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn brw_01_cookies_never_follow_a_redirect_to_another_site() {
        let origin = FakeServer::start().await.unwrap();
        let other = FakeServer::start().await.unwrap();
        origin.redirect("/telecharger", 302, &other.url("/miroir.bin"));
        other.serve("/miroir.bin", FileSpec::new(content(1000)));
        let dir = tempfile::tempdir().unwrap();
        let mut cross = job(&origin.url("/telecharger"), dir.path(), 1);
        cross.request.cookie = Some(Secret::new("session=abc"));
        cross.request.authorization = Some(Secret::new("Bearer secret"));
        let (result, _) = run(&engine(), cross).await;
        result.unwrap();
        // Autre port = autre origine : ni cookie ni identifiants (NEW-02).
        let mirror = other.log();
        assert_ne!(mirror.len(), 0);
        assert!(
            mirror
                .iter()
                .all(|l| l.cookie.is_none() && l.authorization.is_none())
        );
        assert!(
            origin
                .log()
                .iter()
                .all(|l| l.cookie.as_deref() == Some("session=abc"))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_03_each_resumption_sends_if_range_and_a_changed_file_restarts_cleanly() {
        let server = FakeServer::start().await.unwrap();
        let old = content(2 * MIB);
        let new: Bytes = old
            .iter()
            .map(|b| b.wrapping_add(1))
            .collect::<Vec<u8>>()
            .into();
        let old_copy = old.clone();
        let mut spec = FileSpec::new(old);
        // Le fichier change après la sonde et la première plage.
        spec.change_after = Some((2, new.clone()));
        server.serve("/change.bin", spec);
        let dir = tempfile::tempdir().unwrap();
        let engine = engine();
        let first = job(&server.url("/change.bin"), dir.path(), 2);
        let (result, updates) = run(&engine, first.clone()).await;
        assert!(
            matches!(result, Err(EngineError::FileChanged)),
            "{result:?}"
        );
        // Chaque requête de plage portait le validateur.
        assert!(
            server
                .log()
                .iter()
                .filter(|l| l.range.as_deref().is_some_and(|r| r != "bytes=0-0"))
                .all(|l| l.if_range.as_deref() == Some("\"tresse-v1\""))
        );
        // Nouvelle tentative avec l'ancien validateur : tout repart du début, sans mélange.
        let (partial, validator) = updates
            .iter()
            .find_map(|u| match u {
                Update::Started {
                    partial_file,
                    remote,
                    ..
                } => Some((partial_file.clone(), remote.validator.clone())),
                Update::Progress { .. } | Update::Live { .. } => None,
            })
            .unwrap();
        // Avec une progression enregistrée (le premier Mio de l'ancienne version écrit, plan
        // construit ici pour ne pas dépendre du moment de l'erreur) : le plan est abandonné, rien de
        // l'ancienne version ne reste.
        let mib = MIB as u64;
        let mut written = std::fs::read(&partial).unwrap_or_default();
        written.resize(2 * MIB, 0);
        written[..MIB].copy_from_slice(&old_copy[..MIB]);
        std::fs::write(&partial, &written).unwrap();
        let plan = Some(
            tresse_core::SegmentPlan::new(
                ByteCount::new(2 * mib),
                vec![
                    tresse_core::Segment::with_downloaded(
                        tresse_core::ByteRange::new(0, mib - 1).unwrap(),
                        ByteCount::new(mib),
                    )
                    .unwrap(),
                    tresse_core::Segment::new(
                        tresse_core::ByteRange::new(mib, 2 * mib - 1).unwrap(),
                    ),
                ],
            )
            .unwrap(),
        );
        let received = ByteCount::ZERO;
        let mut retry = first;
        retry.resume = Some(Resume {
            plan,
            received,
            validator,
            partial_file: partial,
        });
        let (result, _) = run(&engine, retry).await;
        assert_eq!(std::fs::read(result.unwrap().path).unwrap(), new);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_15_disk_space_is_checked_before_preallocation() {
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(1000));
        spec.announced_size = Some(1 << 60);
        server.serve("/geant.iso", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/geant.iso"), dir.path(), 4)).await;
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::DiskFull), "{error:?}");
        assert_eq!(error.kind(), ErrorKind::Disk);
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "rien de préalloué"
        );
    }

    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_16_a_downloaded_file_is_never_executable() {
        use std::os::unix::fs::PermissionsExt;
        let server = FakeServer::start().await.unwrap();
        let mut spec = FileSpec::new(content(4096));
        spec.content_disposition = Some("attachment; filename=installeur.sh".to_owned());
        server.serve("/installeur", spec);
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&engine(), job(&server.url("/installeur"), dir.path(), 2)).await;
        let mode = std::fs::metadata(result.unwrap().path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0, "{mode:o}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn two_downloads_of_the_same_name_never_overwrite_each_other() {
        let server = FakeServer::start().await.unwrap();
        let a = content(MIB);
        let b: Bytes = a.iter().rev().copied().collect::<Vec<u8>>().into();
        server.serve("/a/doc.pdf", FileSpec::new(a.clone()));
        server.serve("/b/doc.pdf", FileSpec::new(b.clone()));
        let dir = tempfile::tempdir().unwrap();
        let engine = engine();
        let mut second = job(&server.url("/b/doc.pdf"), dir.path(), 2);
        second.id = id(2);
        let (ra, rb) = tokio::join!(
            run(&engine, job(&server.url("/a/doc.pdf"), dir.path(), 2)),
            run(&engine, second)
        );
        let (fa, fb) = (ra.0.unwrap(), rb.0.unwrap());
        assert_ne!(fa.path, fb.path);
        assert_eq!(std::fs::read(fa.path).unwrap(), a);
        assert_eq!(std::fs::read(fb.path).unwrap(), b);
    }
}
