//! Import des données d'IDM-REA, au format de `JsonStore.cs` (noms en `PascalCase`).

#[cfg(test)]
mod import {
    use std::path::Path;

    use serde_json::json;
    use tresse_core::{
        ByteCount, Category, CookieBrowser, Cookies, DownloadKind, DownloadState, ErrorKind,
        Failure, FileName, HttpUrl, MediaQuality, RangeSupport, SaveDir,
    };
    use tresse_store::{IdmImport, MAX_IMPORT_FILE, StoreError, StoredDownload, import_idm_rea};

    const ID_ACTIVE: &str = "11111111-1111-4111-8111-111111111111";
    const ID_LOST: &str = "22222222-2222-4222-8222-222222222222";
    const ID_DONE: &str = "33333333-3333-4333-8333-333333333333";
    const ID_FAILED: &str = "44444444-4444-4444-8444-444444444444";
    const ID_MEDIA: &str = "55555555-5555-4555-8555-555555555555";
    const ID_FTP: &str = "66666666-6666-4666-8666-666666666666";
    const ID_UNSORTED: &str = "77777777-7777-4777-8777-777777777777";
    const ID_BROKEN: &str = "88888888-8888-4888-8888-888888888888";

    fn write(dir: &Path, name: &str, value: &serde_json::Value) {
        std::fs::write(dir.join(name), serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }

    fn file_entry(id: &str, folder: &Path, name: &str, status: &str) -> serde_json::Value {
        json!({
            "Id": id,
            "Url": format!("https://exemple.org/fichiers/{name}"),
            "SaveDirectory": folder.display().to_string(),
            "CreatedAt": "2026-11-30T14:05:00.1234567+01:00",
            "Headers": { "Referer": "https://exemple.org/page", "User-Agent": "Mozilla/5.0" },
            "FileName": name,
            "TotalSize": 3000,
            "SupportsRanges": true,
            "ETag": "\"abc\"",
            "LastModified": "2026-11-29T10:00:00+00:00",
            "CompletedAt": null,
            "Status": status,
            "Error": null,
            "Segments": [
                { "Start": 0, "End": 999, "Downloaded": 500 },
                { "Start": 1000, "End": 2999, "Downloaded": 0 }
            ],
            "Kind": "File",
            "Media": null,
            "MediaDownloaded": 0,
            "ErrorKind": null,
            "PartialPath": null,
            "SortRoot": null
        })
    }

    /// Données d'IDM-REA : huit entrées de toutes les sortes, un fichier partiel présent, des
    /// torrents. Renvoie l'import et le dossier des fichiers (gardé vivant par l'appelant).
    fn fixture() -> (IdmImport, tempfile::TempDir) {
        let data = tempfile::tempdir().unwrap();
        let files = tempfile::tempdir().unwrap();
        let folder = files.path();
        // Fichier partiel présent pour le téléchargement actif ; absent pour les autres.
        std::fs::write(folder.join("actif.iso.part"), [0_u8; 500]).unwrap();

        let mut active = file_entry(ID_ACTIVE, folder, "actif.iso", "Downloading");
        active["Headers"]["Cookie"] = json!("session=secret");
        let lost = file_entry(ID_LOST, folder, "rapport?.pdf", "Retrying");
        let mut done = file_entry(ID_DONE, folder, "fini.zip", "Completed");
        done["CompletedAt"] = json!("2026-11-30T15:00:00+01:00");
        let mut failed = file_entry(ID_FAILED, folder, "refuse.exe", "Failed");
        failed["Error"] = json!("Accès refusé : le lien a expiré.");
        failed["ErrorKind"] = json!("Forbidden");
        let media = json!({
            "Id": ID_MEDIA,
            "Url": "https://www.youtube.com/watch?v=essai",
            "SaveDirectory": folder.display().to_string(),
            "CreatedAt": "2026-11-30T16:00:00+01:00",
            "Status": "Paused",
            "Kind": "Media",
            "Media": { "Quality": "mp3", "Compatible": true, "Subtitles": false, "Title": "Conférence: Rust" },
            "MediaDownloaded": 0
        });
        let ftp = json!({
            "Id": ID_FTP,
            "Url": "ftp://exemple.org/f.zip",
            "SaveDirectory": folder.display().to_string(),
            "CreatedAt": "2026-11-30T16:00:00+01:00",
            "Status": "Paused"
        });
        let unsorted = json!({
            "Id": ID_UNSORTED,
            "Url": "https://exemple.org/download.php?id=4",
            "SaveDirectory": folder.display().to_string(),
            "CreatedAt": "2026-11-30T16:00:00+01:00",
            "Status": "Queued",
            "SortRoot": folder.display().to_string()
        });
        let broken = json!({ "Id": ID_BROKEN, "Status": 42 });
        write(
            data.path(),
            "downloads.json",
            &json!([active, lost, done, failed, media, ftp, unsorted, broken]),
        );
        write(data.path(), "torrents.json", &json!([]));
        (import_idm_rea(data.path()).unwrap(), files)
    }

    fn by_id<'a>(import: &'a IdmImport, id: &str) -> &'a StoredDownload {
        import
            .downloads
            .iter()
            .find(|d| d.id.to_string() == id)
            .unwrap_or_else(|| panic!("{id} absent"))
    }

    #[test]
    fn active_downloads_come_back_paused_with_their_partial_file() {
        let (import, files) = fixture();
        let active = by_id(&import, ID_ACTIVE);
        assert_eq!(active.state, DownloadState::Paused);
        assert_eq!(active.downloaded(), ByteCount::new(500));
        assert_eq!(
            active.partial_file,
            Some(files.path().join("actif.iso.part"))
        );
        assert_eq!(
            active.page_url.as_ref().map(HttpUrl::as_str),
            Some("https://exemple.org/page")
        );
        assert_eq!(active.ranges, RangeSupport::Supported);
        assert_eq!(active.validators.etag.as_deref(), Some("\"abc\""));
        assert_eq!(active.category, Category::Archives);
        // 2026-11-30T13:05:00.123Z
        assert_eq!(active.created_at, 1_796_043_900_123);

        // Fichier partiel introuvable : reprise depuis le début ; nom corrigé.
        let lost = by_id(&import, ID_LOST);
        assert_eq!(lost.state, DownloadState::Paused);
        assert_eq!(lost.downloaded(), ByteCount::ZERO);
        assert_eq!(lost.plan.as_ref().map(|p| p.segments().len()), Some(2));
        assert_eq!(
            lost.file_name.as_ref().map(FileName::as_str),
            Some("rapport_.pdf")
        );
        assert_eq!(lost.partial_file, None);
    }

    #[test]
    fn finished_failed_media_and_unsorted_downloads_keep_their_meaning() {
        let (import, files) = fixture();
        let done = by_id(&import, ID_DONE);
        assert_eq!(done.state, DownloadState::Completed);
        assert_eq!(done.completed_at, Some(1_796_047_200_000));
        assert_eq!(done.partial_file, None);

        let failed = by_id(&import, ID_FAILED);
        assert_eq!(failed.state, DownloadState::Failed(ErrorKind::Forbidden));
        assert_eq!(
            failed.failure.as_ref().map(Failure::message),
            Some("Accès refusé : le lien a expiré.")
        );

        let media = by_id(&import, ID_MEDIA);
        assert_eq!(media.category, Category::Music);
        let DownloadKind::Media(options) = &media.kind else {
            panic!("vidéo attendue");
        };
        assert_eq!(options.quality, MediaQuality::Mp3);
        assert_eq!(
            options.title.as_ref().map(FileName::as_str),
            Some("Conférence_ Rust")
        );

        let unsorted = by_id(&import, ID_UNSORTED);
        assert_eq!(unsorted.state, DownloadState::Paused);
        assert_eq!(
            unsorted.sort_root.as_ref().map(SaveDir::as_path),
            Some(files.path())
        );
    }

    #[test]
    fn the_report_lists_what_was_left_aside_or_corrected() {
        let (import, _files) = fixture();
        let report = &import.report;
        assert_eq!(import.downloads.len(), 6);
        let skipped: Vec<(&str, &str)> = report
            .skipped
            .iter()
            .map(|a| (a.id.as_str(), a.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                (ID_FTP, "adresse illisible ou non http(s)"),
                (ID_BROKEN, "entrée illisible")
            ]
        );
        assert_eq!(report.cookies_dropped, 1);
        assert_eq!(report.renamed, 1);
        // Le téléchargement en reprise et celui en échec ont perdu leur fichier partiel.
        assert_eq!(report.partial_missing, 2);
        assert!(report.torrents_ignored);
        assert_eq!(import.settings, None);
    }

    #[test]
    fn settings_are_converted_and_torrent_settings_ignored() {
        let data = tempfile::tempdir().unwrap();
        write(
            data.path(),
            "settings.json",
            &json!({
                "MaxConcurrentDownloads": 5,
                "ConnectionsPerDownload": 24,
                "SpeedLimitBytesPerSecond": 0,
                "DefaultSaveDirectory": "C:\\Users\\exemple\\Downloads\\REAIDM",
                "SortByCategory": true,
                "UserAgent": "Mozilla/5.0",
                "MediaQuality": "1080",
                "MediaCompatible": false,
                "MediaSubtitles": true,
                "PlaylistSubfolder": true,
                "CookiesFromBrowser": "firefox",
                "MonitorClipboard": false,
                "AutoRetry": true,
                "MaxRetries": "vingt",
                "StartBeforeConfirmation": true,
                "ShowProgressWindow": true,
                "ShowCompletedWindow": false,
                "ShowErrorWindow": false,
                "TorrentSeeding": "UntilRatio",
                "TorrentPort": 51413,
                "OpenTorrentLinks": true
            }),
        );
        let import = import_idm_rea(data.path()).unwrap();
        let raw = import.settings.unwrap();
        assert_eq!(raw.concurrent_downloads, Some(5));
        // Hors des bornes de Tresse (16) : la normalisation le signalera.
        assert_eq!(raw.connections_per_download, Some(24));
        assert_eq!(
            raw.main_folder.as_deref(),
            Some("C:\\Users\\exemple\\Downloads\\REAIDM")
        );
        assert_eq!(raw.media_quality, Some(MediaQuality::P1080));
        assert_eq!(
            raw.media_compatibility,
            Some(tresse_core::Compatibility::BestQuality)
        );
        assert_eq!(raw.media_subtitles, Some(tresse_core::Subtitles::EmbedFrEn));
        assert_eq!(raw.cookies, Some(Cookies::From(CookieBrowser::Firefox)));
        assert_eq!(raw.monitor_clipboard, Some(false));
        assert_eq!(raw.show_failure_window, Some(false));
        assert_eq!(raw.max_retries, None);
        assert_eq!(import.report.settings_unreadable, ["MaxRetries"]);
        assert!(!import.report.torrents_ignored);
    }

    #[test]
    fn an_empty_folder_imports_nothing() {
        let data = tempfile::tempdir().unwrap();
        let import = import_idm_rea(data.path()).unwrap();
        assert_eq!(import, tresse_store::IdmImport::default());
    }

    #[test]
    fn an_unreadable_list_is_reported_without_failing() {
        let data = tempfile::tempdir().unwrap();
        std::fs::write(data.path().join("downloads.json"), b"{ pas du json").unwrap();
        let import = import_idm_rea(data.path()).unwrap();
        assert_eq!(import.downloads.len(), 0);
        assert_eq!(import.report.skipped.len(), 1);
        assert_eq!(import.report.skipped[0].reason, "fichier illisible");
    }

    #[test]
    fn a_file_over_50_mib_is_refused_without_being_read_entirely() {
        let data = tempfile::tempdir().unwrap();
        let file = std::fs::File::create(data.path().join("downloads.json")).unwrap();
        file.set_len(MAX_IMPORT_FILE + 1).unwrap();
        assert!(matches!(
            import_idm_rea(data.path()),
            Err(StoreError::ImportTooLarge { .. })
        ));
    }
}
