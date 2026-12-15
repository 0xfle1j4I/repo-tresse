//! Base d'état : ouverture, aller-retour, progressions regroupées, base abîmée, lignes illisibles.

#[cfg(test)]
mod store {
    use std::path::{Path, PathBuf};

    use tresse_core::{
        ByteCount, ByteRange, Category, Compatibility, ConnectionCount, DownloadId, DownloadKind,
        DownloadState, ErrorKind, Failure, FileName, HttpUrl, Machine, MediaOptions, MediaQuality,
        RangeSupport, RetryAt, SaveDir, Segment, SegmentPlan, SettingField, Settings, Subtitles,
        Theme,
    };
    use tresse_store::{Anomaly, Progress, Store, StoreError, StoredDownload, Validators};

    fn id(n: u128) -> DownloadId {
        DownloadId::from_uuid(uuid_from(n)).unwrap()
    }

    fn uuid_from(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(0x7f3c_0d2e_5b1a_4c8e_9f60_0000_0000_0000 + n)
    }

    fn base(dir: &Path) -> PathBuf {
        dir.join("etat").join("tresse.db")
    }

    fn file_download(n: u128) -> StoredDownload {
        let total = ByteCount::new(10 * 1024 * 1024);
        let mut plan = SegmentPlan::initial(
            total,
            ConnectionCount::new(4).unwrap(),
            RangeSupport::Supported,
        )
        .unwrap();
        plan.record(0, ByteCount::new(1000)).unwrap();
        StoredDownload {
            id: id(n),
            url: HttpUrl::parse("https://cdimage.debian.org/debian-13-amd64-netinst.iso").unwrap(),
            page_url: Some(HttpUrl::parse("https://www.debian.org/distrib/").unwrap()),
            file_name: Some(FileName::new("debian-13-amd64-netinst.iso").unwrap()),
            save_dir: SaveDir::new(std::env::temp_dir().join("Tresse").join("Archives")).unwrap(),
            category: Category::Archives,
            kind: DownloadKind::File,
            state: DownloadState::Retrying(RetryAt::from_unix_millis(1_764_510_000_000)),
            failure: Some(
                Failure::new(ErrorKind::Busy, "Serveur saturé.")
                    .unwrap()
                    .with_server_detail("503 Service Unavailable"),
            ),
            plan: Some(plan),
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            ranges: RangeSupport::Supported,
            validators: Validators {
                etag: Some("\"5f3a-abc\"".to_owned()),
                last_modified: Some("Sun, 30 Nov 2026 12:00:00 GMT".to_owned()),
            },
            attempts: 2,
            created_at: 1_764_500_000_000 + u64::try_from(n).unwrap(),
            completed_at: None,
            partial_file: None,
            sort_root: None,
        }
    }

    fn media_download(n: u128) -> StoredDownload {
        StoredDownload {
            id: id(n),
            url: HttpUrl::parse("https://www.youtube.com/watch?v=essai").unwrap(),
            page_url: None,
            file_name: None,
            save_dir: SaveDir::new(std::env::temp_dir().join("Tresse").join("Musique")).unwrap(),
            category: Category::Music,
            kind: DownloadKind::Media(MediaOptions {
                quality: MediaQuality::Mp3,
                compatibility: Compatibility::Compatible,
                subtitles: Subtitles::None,
                title: Some(FileName::new("Conférence Rust").unwrap()),
            }),
            state: DownloadState::Paused,
            failure: None,
            plan: None,
            downloaded_without_plan: ByteCount::new(4096),
            announced_size: None,
            ranges: RangeSupport::Unsupported,
            validators: Validators::default(),
            attempts: 0,
            created_at: 1_764_600_000_000,
            completed_at: None,
            partial_file: Some(std::env::temp_dir().join("ailleurs").join("video.part")),
            sort_root: None,
        }
    }

    #[tokio::test]
    async fn a_new_base_is_created_empty() {
        let dir = tempfile::tempdir().unwrap();
        let (store, opened) = Store::open(&base(dir.path())).unwrap();
        assert!(opened.report.created);
        assert_eq!(opened.report.set_aside, None);
        assert_eq!(opened.downloads.downloads, Vec::<StoredDownload>::new());
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn downloads_survive_a_reopening_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        handle.save_download(file_download(1)).await.unwrap();
        handle.save_download(media_download(2)).await.unwrap();
        // Création puis remplacement : la dernière version gagne.
        let mut completed = file_download(3);
        handle.save_download(completed.clone()).await.unwrap();
        completed.state = DownloadState::Completed;
        completed.failure = None;
        completed.completed_at = Some(1_764_520_000_000);
        handle.save_download(completed.clone()).await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        assert!(!opened.report.created);
        let loaded = opened.downloads.downloads;
        assert_eq!(loaded, vec![file_download(1), completed, media_download(2)]);
        assert_eq!(opened.downloads.skipped, Vec::<Anomaly>::new());
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn rel_19_an_unsorted_download_keeps_its_main_folder_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let main = SaveDir::new(std::env::temp_dir().join("REAIDM")).unwrap();
        let mut unsorted = file_download(1);
        unsorted.file_name = None;
        unsorted.save_dir = main.clone();
        unsorted.sort_root = Some(main.clone());
        let (store, _) = Store::open(&path).unwrap();
        store
            .handle()
            .save_download(unsorted.clone())
            .await
            .unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        assert_eq!(opened.downloads.downloads[0].sort_root, Some(main));
        assert_eq!(opened.downloads.downloads[0], unsorted);
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn progress_is_grouped_and_the_latest_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        let download = file_download(1);
        handle.save_download(download.clone()).await.unwrap();
        let plan = download.plan.clone().unwrap();
        for step in 1..=50_u64 {
            let mut segments = plan.segments().to_vec();
            segments[1] =
                Segment::with_downloaded(segments[1].range(), ByteCount::new(step * 100)).unwrap();
            handle.save_progress(Progress {
                id: download.id,
                state: DownloadState::Downloading,
                plan: Some(SegmentPlan::new(plan.total(), segments).unwrap()),
                downloaded_without_plan: ByteCount::ZERO,
                announced_size: None,
                attempts: 0,
            });
        }
        handle.flush().await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        let loaded = &opened.downloads.downloads[0];
        assert_eq!(loaded.state, DownloadState::Downloading);
        let segments = loaded.plan.as_ref().unwrap().segments();
        assert_eq!(segments[1].downloaded(), ByteCount::new(5000));
        assert_eq!(segments[0].downloaded(), ByteCount::new(1000));
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn progress_alone_is_enough_to_resume_after_a_crash() {
        // Enregistré sans plan (taille pas encore connue), puis seulement des progressions :
        // c'est le cas de tout téléchargement tué avant sa fin.
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        let mut download = file_download(1);
        let plan = download.plan.take().unwrap();
        handle.save_download(download.clone()).await.unwrap();
        let mut segments = plan.segments().to_vec();
        segments[0] = Segment::with_downloaded(segments[0].range(), ByteCount::new(4096)).unwrap();
        handle.save_progress(Progress {
            id: download.id,
            state: DownloadState::Downloading,
            plan: Some(SegmentPlan::new(plan.total(), segments).unwrap()),
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            attempts: 0,
        });
        handle.flush().await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        let loaded = opened.downloads.downloads[0].plan.as_ref().unwrap();
        assert_eq!(loaded.total(), plan.total());
        assert_eq!(loaded.segments()[0].downloaded(), ByteCount::new(4096));
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn an_announced_size_survives_without_a_plan() {
        // Serveur sans plages, ou capture coupée avant sa première progression : la taille
        // annoncée revient après un redémarrage, sans plan et sans anomalie signalée.
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        let mut download = file_download(1);
        download.plan = None;
        download.announced_size = Some(ByteCount::new(754));
        handle.save_download(download.clone()).await.unwrap();
        handle.save_progress(Progress {
            id: download.id,
            state: DownloadState::Downloading,
            plan: None,
            downloaded_without_plan: ByteCount::new(100),
            announced_size: download.announced_size,
            attempts: 0,
        });
        handle.flush().await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        let loaded = &opened.downloads.downloads[0];
        assert_eq!(loaded.plan, None);
        assert_eq!(loaded.announced_size, Some(ByteCount::new(754)));
        assert_eq!(loaded.downloaded_without_plan, ByteCount::new(100));
        assert_eq!(opened.downloads.repaired, []);
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn a_full_save_does_not_resurrect_older_progress() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        let mut download = file_download(1);
        handle.save_download(download.clone()).await.unwrap();
        // Progression notée AVANT la fin : elle ne doit pas remplacer l'état Terminé.
        handle.save_progress(Progress {
            id: download.id,
            state: DownloadState::Downloading,
            plan: download.plan.clone(),
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            attempts: 0,
        });
        download.state = DownloadState::Completed;
        download.failure = None;
        handle.save_download(download.clone()).await.unwrap();
        handle.flush().await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        assert_eq!(
            opened.downloads.downloads[0].state,
            DownloadState::Completed
        );
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn removing_a_download_removes_its_segments_and_options() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        handle.save_download(file_download(1)).await.unwrap();
        handle.save_download(media_download(2)).await.unwrap();
        handle.remove(id(1)).await.unwrap();
        handle.remove(id(2)).await.unwrap();
        // Progression d'un téléchargement déjà retiré : ignorée.
        handle.save_progress(Progress {
            id: id(1),
            state: DownloadState::Downloading,
            plan: None,
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            attempts: 0,
        });
        handle.flush().await.unwrap();
        store.close().await.unwrap();

        let conn = rusqlite::Connection::open(&path).unwrap();
        for table in ["downloads", "segments", "media_options"] {
            let count: i64 = conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, 0, "{table}");
        }
    }

    #[tokio::test]
    async fn new_17_a_damaged_base_is_set_aside_and_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let garbage = b"ceci n'est pas une base SQLite, mais il ne faut pas la perdre".repeat(100);
        std::fs::write(&path, &garbage).unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        let aside = opened.report.set_aside.clone().expect("base mise de côté");
        assert!(opened.report.created);
        assert_eq!(
            std::fs::read(&aside).unwrap(),
            garbage,
            "contenu gardé tel quel"
        );
        let handle = store.handle();
        handle.save_download(file_download(1)).await.unwrap();
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        assert_eq!(opened.report.set_aside, None);
        assert_eq!(opened.downloads.downloads.len(), 1);
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn new_18_an_unreadable_row_is_skipped_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let (store, _) = Store::open(&path).unwrap();
        let handle = store.handle();
        handle.save_download(file_download(1)).await.unwrap();
        handle.save_download(file_download(2)).await.unwrap();
        handle.save_download(file_download(3)).await.unwrap();
        store.close().await.unwrap();

        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE downloads SET url = 'ftp://ailleurs.example/f.iso' WHERE id = ?1",
            [id(2).to_string()],
        )
        .unwrap();
        conn.execute(
            "UPDATE downloads SET state = 'inconnu' WHERE id = ?1",
            [id(3).to_string()],
        )
        .unwrap();
        // Segments abîmés : le téléchargement est gardé, sa reprise repartira du début.
        conn.execute(
            "UPDATE segments SET start = 7 WHERE download_id = ?1 AND idx = 0",
            [id(1).to_string()],
        )
        .unwrap();
        drop(conn);

        let (store, opened) = Store::open(&path).unwrap();
        let loaded = &opened.downloads;
        assert_eq!(loaded.downloads.len(), 1);
        assert_eq!(loaded.downloads[0].id, id(1));
        assert_eq!(loaded.downloads[0].plan, None);
        let reasons: Vec<&str> = loaded.skipped.iter().map(|a| a.reason).collect();
        assert_eq!(reasons, ["adresse illisible", "état illisible"]);
        assert_eq!(loaded.skipped[0].id, id(2).to_string());
        assert_eq!(loaded.repaired.len(), 1);
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn settings_survive_a_reopening_and_bad_values_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = base(dir.path());
        let downloads = SaveDir::new(std::env::temp_dir().join("Telechargements")).unwrap();
        let mut settings = Settings::defaults(&downloads);
        settings.theme = Theme::Dark;
        settings.speed_limit = tresse_core::SpeedLimit::from_bytes_per_second(256 * 1024);
        settings.cookies_from_browser = Some(tresse_core::CookieBrowser::Firefox);
        settings.start_with_system = true;
        settings.record_origin_url = true;

        let (store, _) = Store::open(&path).unwrap();
        store
            .handle()
            .save_settings(settings.clone())
            .await
            .unwrap();
        assert_eq!(
            store
                .handle()
                .meta("settingsVersion")
                .await
                .unwrap()
                .as_deref(),
            Some("1")
        );
        store.close().await.unwrap();

        let (store, opened) = Store::open(&path).unwrap();
        let exists = |_: &Path| true;
        let machine = Machine {
            user_downloads: &downloads,
            folder_exists: &exists,
        };
        let normalized = Settings::normalize(&opened.settings.raw, &machine);
        assert_eq!(normalized.settings, settings);
        assert_eq!(opened.settings.unreadable, Vec::<String>::new());
        store.close().await.unwrap();

        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE settings SET value = '\"vert\"' WHERE key = 'theme'",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE settings SET value = '99' WHERE key = 'connectionsPerDownload'",
            [],
        )
        .unwrap();
        drop(conn);
        let (store, opened) = Store::open(&path).unwrap();
        assert_eq!(opened.settings.unreadable, ["theme"]);
        let normalized = Settings::normalize(&opened.settings.raw, &machine);
        assert_eq!(normalized.settings.theme, Theme::System);
        assert_eq!(normalized.corrected, [SettingField::ConnectionsPerDownload]);
        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn a_closed_store_refuses_commands() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = Store::open(&base(dir.path())).unwrap();
        let handle = store.handle();
        store.close().await.unwrap();
        assert!(matches!(
            handle.save_download(file_download(1)).await,
            Err(StoreError::Closed)
        ));
    }

    #[test]
    fn segment_ranges_used_by_the_fixtures_are_valid() {
        // Garde-fou des données de test elles-mêmes.
        assert!(ByteRange::new(0, 9).is_ok());
    }
}
