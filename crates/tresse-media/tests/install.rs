//! Installation vérifiée des outils depuis un faux serveur local (NEW-11, NEW-12, T5.1).

#[cfg(test)]
mod install {
    use std::io::Write;
    use std::path::Path;
    use std::sync::Mutex;
    use std::time::Duration;

    use sha2::Digest;
    use tokio_util::sync::CancellationToken;
    use tresse_core::{FileName, HttpUrl, SpeedLimit};
    use tresse_engine::{ClientConfig, Engine, EngineOptions, ProxyChoice, SyncPolicy};
    use tresse_media::checksums::Sha256;
    use tresse_media::install::{InstallError, InstallProgress, install_missing};
    use tresse_media::tools::{
        Asset, Manifest, Pinned, Platform, Tool, ToolState, ToolsDir, missing, states,
    };
    use tresse_testkit::{FakeServer, FileSpec};

    const PLATFORM: Platform = Platform::LinuxX86_64;
    const FAKE_YT_DLP: &[u8] = b"#!/bin/sh\necho 2026.11.23\n";

    fn engine() -> Engine {
        let config = ClientConfig {
            proxy: ProxyChoice::Direct,
            read_timeout: Duration::from_secs(2),
            ..ClientConfig::default()
        };
        let options = EngineOptions {
            retry_base: Duration::from_millis(20),
            max_failures: 3,
            sync: SyncPolicy {
                every: Duration::from_millis(50),
                bytes: 1024 * 1024,
            },
            queue: 16,
        };
        Engine::new(&config, SpeedLimit::Unlimited, options).unwrap()
    }

    fn sha256(content: &[u8]) -> Sha256 {
        Sha256::from_bytes(sha2::Sha256::digest(content).into())
    }

    fn deno_zip() -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        writer
            .start_file("deno", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"\x7fELF faux deno").unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn asset(server: &FakeServer, name: &str, content: &[u8]) -> Asset {
        Asset {
            url: HttpUrl::parse(&server.url(&format!("/{name}"))).unwrap(),
            file_name: FileName::new(name).unwrap(),
            sha256: sha256(content),
            size: content.len() as u64,
        }
    }

    fn pinned(version: &str, linux: Option<Asset>) -> Pinned {
        Pinned {
            version: version.to_owned(),
            windows_x86_64: None,
            linux_x86_64: linux,
        }
    }

    /// yt-dlp et Deno servis par le faux serveur ; ffmpeg vient du système (aucun fichier).
    async fn setup() -> (FakeServer, Asset, Asset) {
        let server = FakeServer::start().await.unwrap();
        server.serve("/yt-dlp_linux", FileSpec::new(FAKE_YT_DLP.to_vec()));
        let zip = deno_zip();
        server.serve("/deno.zip", FileSpec::new(zip.clone()));
        let yt_dlp = asset(&server, "yt-dlp_linux", FAKE_YT_DLP);
        let deno = asset(&server, "deno.zip", &zip);
        (server, yt_dlp, deno)
    }

    fn manifest(yt_dlp: Asset, deno: Asset) -> Manifest {
        Manifest::from_pinned(
            pinned("2026.11.23", Some(yt_dlp)),
            pinned("v2.9.8", Some(deno)),
            pinned("autobuild-2026-10-31-18-18", None),
        )
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn pinned_tools_are_installed_verified_and_old_versions_removed() {
        let (_server, yt_dlp, deno) = setup().await;
        let manifest = manifest(yt_dlp, deno);
        let root = tempfile::tempdir().unwrap();
        let dir = ToolsDir::new(root.path());
        std::fs::create_dir_all(root.path().join("yt-dlp-2020.01.01")).unwrap();
        std::fs::write(root.path().join("yt-dlp-2020.01.01/yt-dlp"), b"vieux").unwrap();
        let seen = Mutex::new(Vec::new());
        let report = |progress: InstallProgress| seen.lock().unwrap().push(progress);

        install_missing(
            &engine(),
            &dir,
            &manifest,
            PLATFORM,
            &report,
            &CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_eq!(names(root.path()), ["deno-v2.9.8", "yt-dlp-2026.11.23"]);
        let yt_dlp = root.path().join("yt-dlp-2026.11.23/yt-dlp");
        assert_eq!(std::fs::read(&yt_dlp).unwrap(), FAKE_YT_DLP);
        assert_eq!(
            std::fs::read(root.path().join("deno-v2.9.8/deno")).unwrap(),
            b"\x7fELF faux deno"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&yt_dlp).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        assert_eq!(missing(&dir, &manifest, PLATFORM), [] as [Tool; 0]);
        let states = states(&dir, &manifest, PLATFORM);
        assert!(matches!(&states[0].1, ToolState::Available { path, .. } if *path == yt_dlp));

        let seen = seen.into_inner().unwrap();
        let last = seen.last().unwrap();
        assert_eq!(
            (last.tool, last.index, last.count),
            (Tool::Deno, 2, 2),
            "{seen:?}"
        );
        assert_eq!(last.downloaded, last.total);
    }

    #[tokio::test]
    async fn new_11_a_wrong_checksum_refuses_the_installation_before_any_extraction() {
        let (_server, yt_dlp, mut deno) = setup().await;
        deno.sha256 = sha256(b"autre contenu");
        let manifest = manifest(yt_dlp, deno);
        let root = tempfile::tempdir().unwrap();
        let dir = ToolsDir::new(root.path());

        let result = install_missing(
            &engine(),
            &dir,
            &manifest,
            PLATFORM,
            &|_| {},
            &CancellationToken::new(),
        )
        .await;

        assert!(
            matches!(result, Err(InstallError::HashMismatch { tool: "Deno" })),
            "{result:?}"
        );
        // yt-dlp, vérifié, est installé ; de Deno, rien : ni dossier, ni archive, ni extraction.
        assert_eq!(names(root.path()), ["yt-dlp-2026.11.23"]);
        assert_eq!(missing(&dir, &manifest, PLATFORM), [Tool::Deno]);
    }

    #[tokio::test]
    async fn new_11_a_server_sending_another_size_is_refused() {
        let (_server, mut yt_dlp, deno) = setup().await;
        yt_dlp.size -= 1;
        let manifest = manifest(yt_dlp, deno);
        let root = tempfile::tempdir().unwrap();
        let dir = ToolsDir::new(root.path());

        let result = install_missing(
            &engine(),
            &dir,
            &manifest,
            PLATFORM,
            &|_| {},
            &CancellationToken::new(),
        )
        .await;

        assert!(
            matches!(result, Err(InstallError::SizeMismatch { tool: "yt-dlp" })),
            "{result:?}"
        );
        assert_eq!(names(root.path()), [] as [String; 0]);
    }

    #[tokio::test]
    async fn an_unreachable_server_reports_a_download_error_in_french() {
        let (server, yt_dlp, deno) = setup().await;
        let mut yt_dlp = yt_dlp;
        yt_dlp.url = HttpUrl::parse(&server.url("/absent")).unwrap();
        let manifest = manifest(yt_dlp, deno);
        let root = tempfile::tempdir().unwrap();

        let error = install_missing(
            &engine(),
            &ToolsDir::new(root.path()),
            &manifest,
            PLATFORM,
            &|_| {},
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, InstallError::Download { tool: "yt-dlp", .. }),
            "{error:?}"
        );
        assert!(
            error
                .user_message()
                .starts_with("Téléchargement de yt-dlp impossible")
        );
        assert_eq!(names(root.path()), [] as [String; 0]);
    }

    /// Installation réelle des outils épinglés depuis GitHub (réseau ; lancer avec
    /// `cargo test -p tresse-media --test install -- --ignored`).
    #[tokio::test]
    #[ignore = "réseau : télécharge les vrais outils épinglés (environ 80 Mio)"]
    async fn real_pinned_tools_install_from_github() {
        let Some(platform) = Platform::current() else {
            return;
        };
        let manifest = Manifest::builtin().unwrap();
        let root = tempfile::tempdir().unwrap();
        let dir = ToolsDir::new(root.path());
        let config = ClientConfig::default();
        let engine = Engine::new(&config, SpeedLimit::Unlimited, EngineOptions::default()).unwrap();

        install_missing(
            &engine,
            &dir,
            &manifest,
            platform,
            &|_| {},
            &CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_eq!(missing(&dir, &manifest, platform), [] as [Tool; 0]);
        let yt_dlp = dir.executable(Tool::YtDlp, manifest.pinned(Tool::YtDlp), platform);
        let output = std::process::Command::new(&yt_dlp)
            .args(["--ignore-config", "--version"])
            .current_dir(root.path())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            manifest.pinned(Tool::YtDlp).version
        );
    }
}
