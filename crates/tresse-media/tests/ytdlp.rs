//! yt-dlp de bout en bout contre le faux yt-dlp de `tresse-testkit` (T5.2, T5.5 à T5.7).
//!
//! Ce binaire de test se lance lui-même à la place de yt-dlp : appelé avec `--ignore-config` en
//! premier argument, il joue le faux yt-dlp ; sinon il exécute les tests (`harness = false`, d'où
//! le petit lanceur ci-dessous). Le faux refuse tout appel hors contrat (pas de `--ignore-config`
//! en tête, pas de `--` avant l'adresse, `-U` ou `--exec`) : chaque test vérifie aussi ce contrat.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "binaire de test sans harnais : un échec est un échec de test"
)]

use std::ffi::OsString;
use std::future::Future;
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tresse_core::{
    Compatibility, ConnectionCount, DownloadId, ErrorKind, FileName, HttpUrl, MediaOptions,
    MediaQuality, SpeedLimit, Subtitles,
};
use tresse_engine::OriginNote;
use tresse_media::arguments::{DownloadSpec, PageHeaders, Scope, ToolPaths};
use tresse_media::progress::MediaProgress;
use tresse_media::ytdlp::{AnalysisRequest, MediaFailure, analyze, download};
use tresse_testkit::fake_ytdlp;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--ignore-config") {
        return ExitCode::from(fake_ytdlp::main(&args));
    }
    run_all(&args)
}

type Test = fn() -> Pin<Box<dyn Future<Output = ()> + Send>>;

macro_rules! tests {
    ($($name:ident),* $(,)?) => {
        &[$((stringify!($name), (|| Box::pin($name())) as Test)),*]
    };
}

fn run_all(args: &[OsString]) -> ExitCode {
    let filter = args
        .iter()
        .filter_map(|arg| arg.to_str())
        .find(|arg| !arg.starts_with('-'));
    // Tests réels (réseau) : seulement avec `-- --ignored`, comme `#[ignore]`.
    if args
        .iter()
        .any(|arg| arg == "--ignored" || arg == "--include-ignored")
    {
        let real: &[(&str, Test)] = tests![real_public_domain_video_is_analyzed_and_downloaded];
        return run_list(real, filter);
    }
    let list: &[(&str, Test)] = tests![
        download_names_the_file_after_the_title_and_removes_leftovers,
        a_chosen_title_wins_and_an_existing_file_is_never_overwritten,
        new_07_a_video_notes_its_origin_only_when_asked,
        med_16_an_unavailable_video_is_explained_in_french,
        rel_12_network_errors_are_transient_for_a_new_attempt,
        cancelling_kills_the_whole_process_tree,
        a_download_without_file_fails_cleanly,
        a_file_announced_outside_the_directory_is_never_used,
        a_missing_program_is_reported,
        analysis_reads_a_single_video,
        analysis_reads_a_playlist,
        analysis_of_an_unavailable_video_is_explained,
        an_analysis_that_takes_too_long_is_stopped,
    ];
    run_list(list, filter)
}

fn run_list(list: &[(&str, Test)], filter: Option<&str>) -> ExitCode {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut stdout = std::io::stdout().lock();
    let (mut passed, mut failed) = (0_usize, 0_usize);
    for (name, test) in list {
        if filter.is_some_and(|filter| !name.contains(filter)) {
            continue;
        }
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| runtime.block_on(test())));
        let verdict = if outcome.is_ok() {
            passed += 1;
            "ok"
        } else {
            failed += 1;
            "FAILED"
        };
        let _ = writeln!(stdout, "test {name} ... {verdict}");
    }
    let status = if failed == 0 { "ok" } else { "FAILED" };
    let _ = writeln!(
        stdout,
        "\ntest result: {status}. {passed} passed; {failed} failed"
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Le faux yt-dlp : ce binaire lui-même.
fn tools() -> ToolPaths {
    ToolPaths {
        yt_dlp: std::env::current_exe().unwrap(),
        deno: None,
        ffmpeg: None,
    }
}

fn id() -> DownloadId {
    DownloadId::parse("01234567-89ab-cdef-8111-111111111111").unwrap()
}

fn url(scenario: &str) -> HttpUrl {
    HttpUrl::parse(&format!("https://exemple.invalid/{scenario}")).unwrap()
}

fn options(title: Option<&str>) -> MediaOptions {
    MediaOptions {
        quality: MediaQuality::P1080,
        compatibility: Compatibility::Compatible,
        subtitles: Subtitles::None,
        title: title.map(FileName::sanitize),
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

struct Place {
    _root: tempfile::TempDir,
    work: PathBuf,
    save: PathBuf,
}

fn place() -> Place {
    let root = tempfile::tempdir().unwrap();
    let work = root.path().join("travail");
    let save = root.path().join("Vidéos");
    Place {
        _root: root,
        work,
        save,
    }
}

async fn fetch(
    place: &Place,
    scenario: &str,
    title: Option<&str>,
    on_progress: impl FnMut(&MediaProgress) + Send,
    cancel: &CancellationToken,
) -> Result<tresse_engine::Finished, MediaFailure> {
    let url = url(scenario);
    let options = options(title);
    let headers = PageHeaders::default();
    let spec = DownloadSpec {
        id: id(),
        url: &url,
        save_dir: &place.save,
        temp_dir: None,
        options: &options,
        connections: ConnectionCount::DEFAULT,
        speed_limit: SpeedLimit::Unlimited,
        headers: &headers,
        cookies: None,
        origin: OriginNote::MarkOnly,
    };
    download(&tools(), &place.work, &spec, None, on_progress, cancel).await
}

async fn download_names_the_file_after_the_title_and_removes_leftovers() {
    let place = place();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = {
        let seen = Arc::clone(&seen);
        move |progress: &MediaProgress| {
            seen.lock()
                .unwrap()
                .push((progress.downloaded(), progress.total()));
        }
    };

    let finished = fetch(&place, "ok", None, record, &CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(finished.file_name.as_str(), "Mon clip _ essai.mp4");
    assert_eq!(finished.path, place.save.join("Mon clip _ essai.mp4"));
    assert_eq!(finished.size.get(), fake_ytdlp::FINAL_CONTENT.len() as u64);
    assert_eq!(
        std::fs::read(&finished.path).unwrap(),
        fake_ytdlp::FINAL_CONTENT
    );
    // Restes de yt-dlp retirés (sous-titre non intégré compris) ; dossier de travail vide.
    assert_eq!(names(&place.save), ["Mon clip _ essai.mp4"]);
    assert_eq!(names(&place.work), [] as [String; 0]);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.last(), Some(&(17, Some(17))), "{seen:?}");
    assert!(seen.iter().any(|(downloaded, _)| *downloaded == 5));
}

/// Linux : l'attribut posé sur le fichier de travail suit le renommage final (ADR-0015).
async fn new_07_a_video_notes_its_origin_only_when_asked() {
    #[cfg(target_os = "linux")]
    {
        use tresse_engine::{ORIGIN_ATTRIBUTE, REFERRER_ATTRIBUTE};

        let place = place();
        let quiet = fetch(&place, "ok", None, |_| {}, &CancellationToken::new())
            .await
            .unwrap();
        let url = url("ok");
        let referer = HttpUrl::parse("https://exemple.org/page?id=7").unwrap();
        let options = options(None);
        let headers = PageHeaders::default();
        let spec = DownloadSpec {
            id: DownloadId::parse("01234567-89ab-cdef-8222-222222222222").unwrap(),
            url: &url,
            save_dir: &place.save,
            temp_dir: None,
            options: &options,
            connections: ConnectionCount::DEFAULT,
            speed_limit: SpeedLimit::Unlimited,
            headers: &headers,
            cookies: None,
            origin: OriginNote::WithAttributes,
        };
        let noted = download(
            &tools(),
            &place.work,
            &spec,
            Some(&referer),
            |_| {},
            &CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_ne!(noted.path, quiet.path);
        assert_eq!(xattr::get(&quiet.path, ORIGIN_ATTRIBUTE).unwrap(), None);
        assert_eq!(
            xattr::get(&noted.path, ORIGIN_ATTRIBUTE)
                .unwrap()
                .as_deref(),
            Some(&b"https://exemple.invalid/ok"[..])
        );
        assert_eq!(
            xattr::get(&noted.path, REFERRER_ATTRIBUTE)
                .unwrap()
                .as_deref(),
            Some(&b"https://exemple.org/page"[..])
        );
    }
}

async fn a_chosen_title_wins_and_an_existing_file_is_never_overwritten() {
    let place = place();
    std::fs::create_dir_all(&place.save).unwrap();
    std::fs::write(place.save.join("Choisi.mp4"), b"a garder").unwrap();

    let finished = fetch(
        &place,
        "ok",
        Some("Choisi"),
        |_| {},
        &CancellationToken::new(),
    )
    .await
    .unwrap();

    assert_eq!(finished.file_name.as_str(), "Choisi (1).mp4");
    assert_eq!(
        std::fs::read(place.save.join("Choisi.mp4")).unwrap(),
        b"a garder"
    );
}

async fn med_16_an_unavailable_video_is_explained_in_french() {
    let place = place();
    let failure = fetch(
        &place,
        "indisponible",
        None,
        |_| {},
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Media);
    assert!(
        failure.message.starts_with("Vidéo indisponible"),
        "{failure:?}"
    );
    assert!(!failure.kind.is_transient());
}

async fn rel_12_network_errors_are_transient_for_a_new_attempt() {
    let place = place();
    let failure = fetch(&place, "reseau", None, |_| {}, &CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Connection, "{failure:?}");
    assert!(failure.kind.is_transient());
    assert!(
        failure.detail.is_some(),
        "message de yt-dlp gardé en détail"
    );
}

async fn cancelling_kills_the_whole_process_tree() {
    let place = place();
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let failure = tokio::time::timeout(
        Duration::from_secs(20),
        fetch(
            &place,
            "lent",
            None,
            move |progress| {
                if progress.started() {
                    stop.cancel();
                }
            },
            &cancel,
        ),
    )
    .await
    .expect("l'annulation doit arrêter yt-dlp sans attendre")
    .unwrap_err();
    assert_eq!(failure, MediaFailure::cancelled());

    // Le petit-enfant (ffmpeg dans la vraie vie) est tué avec le reste du groupe.
    #[cfg(target_os = "linux")]
    {
        let pid = std::fs::read_to_string(place.save.join("enfant.pid")).unwrap();
        let status = format!("/proc/{}/status", pid.trim());
        let mut gone = false;
        for _ in 0..200 {
            let state = std::fs::read_to_string(&status).unwrap_or_default();
            if state.is_empty() || state.contains("State:\tZ") {
                gone = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(gone, "petit-enfant {pid} encore en vie");
    }
}

async fn a_download_without_file_fails_cleanly() {
    let place = place();
    let failure = fetch(
        &place,
        "sans-fichier",
        None,
        |_| {},
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Media);
    assert!(
        failure.message.contains("sans produire de fichier"),
        "{failure:?}"
    );
}

async fn a_file_announced_outside_the_directory_is_never_used() {
    let place = place();
    let failure = fetch(
        &place,
        "hors-dossier",
        None,
        |_| {},
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(
        failure.message.contains("sans produire de fichier"),
        "{failure:?}"
    );
    assert_eq!(names(&place.save), [] as [String; 0]);
    let outside = std::env::temp_dir().join("tresse-hors-dossier.mp4");
    assert!(
        outside.exists(),
        "le fichier annoncé ailleurs n'est ni déplacé ni supprimé"
    );
    let _ = std::fs::remove_file(outside);
}

async fn a_missing_program_is_reported() {
    let place = place();
    let mut tools = tools();
    tools.yt_dlp = place.work.join("absent");
    let url = url("ok");
    let headers = PageHeaders::default();
    let request = AnalysisRequest::new(&url, Scope::Single, &headers, None);
    let failure = analyze(&tools, &place.work, &request, &CancellationToken::new())
        .await
        .unwrap_err();
    assert!(
        failure.message.starts_with("yt-dlp n'a pas pu démarrer"),
        "{failure:?}"
    );
}

async fn analysis_reads_a_single_video() {
    let place = place();
    let url = url("ok");
    let headers = PageHeaders::default();
    let request = AnalysisRequest::new(&url, Scope::Single, &headers, None);
    let analysis = analyze(&tools(), &place.work, &request, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(analysis.title, fake_ytdlp::TITLE);
    assert_eq!(analysis.formats.len(), 2);
    assert_eq!(analysis.available_heights(), [1080]);
}

async fn analysis_reads_a_playlist() {
    let place = place();
    let url = url("playlist");
    let headers = PageHeaders::default();
    let request = AnalysisRequest::new(&url, Scope::Playlist, &headers, None);
    let analysis = analyze(&tools(), &place.work, &request, &CancellationToken::new())
        .await
        .unwrap();
    assert!(analysis.is_playlist);
    assert_eq!(analysis.entries.len(), 2);
}

async fn analysis_of_an_unavailable_video_is_explained() {
    let place = place();
    let url = url("indisponible");
    let headers = PageHeaders::default();
    let request = AnalysisRequest::new(&url, Scope::Single, &headers, None);
    let failure = analyze(&tools(), &place.work, &request, &CancellationToken::new())
        .await
        .unwrap_err();
    assert!(
        failure.message.starts_with("Vidéo indisponible"),
        "{failure:?}"
    );
}

async fn an_analysis_that_takes_too_long_is_stopped() {
    let place = place();
    let url = url("lent");
    let headers = PageHeaders::default();
    let mut request = AnalysisRequest::new(&url, Scope::Single, &headers, None);
    request.timeout = Duration::from_millis(500);
    let started = std::time::Instant::now();
    let failure = analyze(&tools(), &place.work, &request, &CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Timeout, "{failure:?}");
    assert!(started.elapsed() < Duration::from_secs(10));
}

/// Film du domaine public (Jules Janssen, 1874 ; Public Domain Mark 1.0 sur archive.org), 5 s.
const PUBLIC_DOMAIN_VIDEO: &str =
    "https://archive.org/details/1874PierreJulesCsarJanssenPassageDeVenus.webm.360p";

/// Vrais outils épinglés (installés une fois dans le dossier temporaire de `target/`), vraie
/// analyse et vrai téléchargement d'un film du domaine public.
async fn real_public_domain_video_is_analyzed_and_downloaded() {
    use tresse_engine::{ClientConfig, Engine, EngineOptions};
    use tresse_media::install::install_missing;
    use tresse_media::tools::{Manifest, Platform, ToolsDir, states, tool_paths};

    let Some(platform) = Platform::current() else {
        return;
    };
    let tools_dir = ToolsDir::new(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("outils-reels"));
    let manifest = Manifest::builtin().unwrap();
    let engine = Engine::new(
        &ClientConfig::default(),
        SpeedLimit::Unlimited,
        EngineOptions::default(),
    )
    .unwrap();
    let cancel = CancellationToken::new();
    install_missing(&engine, &tools_dir, &manifest, platform, &|_| {}, &cancel)
        .await
        .unwrap();
    let tools = tool_paths(&states(&tools_dir, &manifest, platform)).unwrap();

    let place = place();
    let url = HttpUrl::parse(PUBLIC_DOMAIN_VIDEO).unwrap();
    let headers = PageHeaders::default();
    let request = AnalysisRequest::new(&url, Scope::Single, &headers, None);
    let analysis = analyze(&tools, &place.work, &request, &cancel)
        .await
        .unwrap();
    assert_eq!(analysis.title, "Passage De Venus (1874)");
    assert_ne!(analysis.formats.len(), 0);

    let mut options = options(None);
    options.quality = MediaQuality::P360;
    let spec = DownloadSpec {
        id: id(),
        url: &url,
        save_dir: &place.save,
        temp_dir: None,
        options: &options,
        connections: ConnectionCount::DEFAULT,
        speed_limit: SpeedLimit::Unlimited,
        headers: &headers,
        cookies: None,
        origin: OriginNote::MarkOnly,
    };
    let finished = download(&tools, &place.work, &spec, None, |_| {}, &cancel)
        .await
        .unwrap();
    assert!(
        finished
            .file_name
            .as_str()
            .starts_with("Passage De Venus (1874)."),
        "{finished:?}"
    );
    assert!(finished.size.get() > 100_000, "{finished:?}");
    assert_eq!(names(&place.save), [finished.file_name.as_str().to_owned()]);
}
