//! Vidéos dans la file, en temps simulé, avec le faux exécuteur (catalogue : MED-20, MED-21,
//! REL-12 ; installation des outils partagée, analyses et cache).

use std::time::Duration;

use tresse_api::{
    AddMediaRequest, AnalysisScope, AnalyzeRequest, BackendEvent, Category, Compatibility,
    DownloadKind, DownloadStatus, ErrorCode, IdRequest, MediaOptions, MediaQuality, RemoveFiles,
    RemoveRequest, StartMode, Subtitles, ToolState,
};
use tresse_core::ErrorKind;

use super::media::InstallFailure;
use super::tests::{Fake, MIB, MediaStep, files_ending, get, launch, status, until};
use crate::ServiceHandle;

fn options(title: Option<&str>) -> MediaOptions {
    MediaOptions {
        quality: MediaQuality::P720,
        compatibility: Compatibility::Compatible,
        subtitles: Subtitles::None,
        title: title.map(str::to_owned),
    }
}

async fn add_media(
    service: &ServiceHandle,
    path: &str,
    title: Option<&str>,
) -> tresse_api::DownloadSnapshot {
    service
        .add_media(AddMediaRequest {
            url: format!("https://www.youtube.com{path}"),
            save_dir: None,
            options: options(title),
            start_mode: StartMode::Now,
        })
        .await
        .unwrap()
}

fn ready_fake() -> Fake {
    let fake = Fake::default();
    fake.book(|book| book.tools_ready = true);
    fake
}

#[tokio::test(start_paused = true)]
async fn a_video_is_downloaded_into_videos_under_its_title() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    let (service, actor) = launch(dir.path(), &fake);

    let added = add_media(&service, "/watch-ok", Some("Mon clip : essai")).await;
    assert_eq!(added.kind, DownloadKind::Media);
    assert_eq!(added.category, Category::Videos);
    assert_eq!(added.display_name, "Mon clip _ essai");
    assert!(added.save_dir.ends_with("Vidéos"), "{}", added.save_dir);

    let done = status(&service, &added.id, DownloadStatus::Completed).await;
    assert_eq!(done.file_name.as_deref(), Some("Mon clip _ essai.mp4"));
    // Taille du fichier fini, pas l'estimation de yt-dlp : 100 % (recette du 2026-12-01).
    assert_eq!(done.downloaded_bytes, MIB);
    assert_eq!(done.total_bytes, Some(MIB));
    assert_eq!(
        files_ending(dir.path(), ".part"),
        Vec::<std::path::PathBuf>::new()
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_07_the_origin_setting_reaches_yt_dlp() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    let (service, actor) = launch(dir.path(), &fake);
    let mut settings = service.settings().await.unwrap();
    settings.record_origin_url = true;
    service
        .update_settings(tresse_api::UpdateSettingsRequest { settings })
        .await
        .unwrap();

    let added = add_media(&service, "/watch-ok", None).await;
    status(&service, &added.id, DownloadStatus::Completed).await;

    assert_eq!(
        fake.origins(),
        [(
            "/watch-ok".to_owned(),
            tresse_engine::OriginNote::WithAttributes
        )]
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn med_20_removing_a_media_download_deletes_only_its_work_files() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    fake.script_media("/watch-long", &[MediaStep::Hang]);
    let (service, actor) = launch(dir.path(), &fake);
    let added = add_media(&service, "/watch-long", Some("Clip")).await;
    status(&service, &added.id, DownloadStatus::Downloading).await;
    let videos = std::path::PathBuf::from(&added.save_dir);
    // Un fichier de l'utilisateur et les fichiers de travail d'une autre vidéo, à côté.
    std::fs::write(videos.join("Clip.mp4"), b"a garder").unwrap();
    std::fs::write(videos.join("tresse-9222222222222222.f137.mp4"), b"autre").unwrap();
    assert_eq!(files_ending(&videos, ".part").len(), 1);

    service
        .remove(RemoveRequest {
            id: added.id.clone(),
            files: RemoveFiles::Keep,
        })
        .await
        .unwrap();
    for _ in 0..200 {
        if files_ending(&videos, ".part").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    assert_eq!(
        files_ending(&videos, ".part"),
        Vec::<std::path::PathBuf>::new()
    );
    assert!(videos.join("Clip.mp4").exists());
    assert!(videos.join("tresse-9222222222222222.f137.mp4").exists());
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn med_21_media_download_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    fake.script_media("/watch-long", &[MediaStep::Hang]);
    let (service, actor) = launch(dir.path(), &fake);
    let added = add_media(&service, "/watch-long", Some("Mon clip")).await;
    until(&service, &added.id, |s| s.downloaded_bytes >= 3 * MIB).await;
    service.shutdown().await.unwrap();
    actor.await.unwrap();

    let (service, actor) = launch(dir.path(), &fake);
    let again = get(&service, &added.id).await;
    assert_eq!(again.kind, DownloadKind::Media);
    assert_eq!(again.status, DownloadStatus::Paused);
    assert_eq!(again.display_name, "Mon clip");
    assert_eq!(again.category, Category::Videos);
    assert_eq!(again.downloaded_bytes, 3 * MIB);
    // La reprise relance yt-dlp avec les mêmes options ; ses fichiers de travail l'attendent.
    service
        .start(IdRequest {
            id: added.id.clone(),
        })
        .await
        .unwrap();
    let done = status(&service, &added.id, DownloadStatus::Completed).await;
    assert_eq!(done.file_name.as_deref(), Some("Mon clip.mp4"));
    assert_eq!(fake.book(|book| book.media_starts.len()), 2);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn rel_12_media_downloads_insist_on_network_errors() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    fake.script_media(
        "/watch-coupe",
        &[
            MediaStep::Fail(ErrorKind::Connection),
            MediaStep::Fail(ErrorKind::Connection),
            MediaStep::Complete {
                size: MIB,
                seconds: 1,
            },
        ],
    );
    let (service, actor) = launch(dir.path(), &fake);
    let added = add_media(&service, "/watch-coupe", None).await;
    let retrying = status(&service, &added.id, DownloadStatus::Retrying).await;
    let failure = retrying.failure.unwrap();
    assert_eq!(failure.message, "Coupure simulée.");
    assert_eq!(
        failure.server_detail.as_deref(),
        Some("ERROR: Connection reset by peer")
    );
    let done = status(&service, &added.id, DownloadStatus::Completed).await;
    assert_eq!(done.file_name.as_deref(), Some("Titre de yt-dlp.mp4"));
    assert_eq!(fake.book(|book| book.media_starts.len()), 3);

    // Une vidéo indisponible n'est pas retentée.
    fake.script_media("/watch-absente", &[MediaStep::Fail(ErrorKind::Media)]);
    let gone = add_media(&service, "/watch-absente", None).await;
    status(&service, &gone.id, DownloadStatus::Failed).await;
    assert_eq!(fake.book(|book| book.media_starts.len()), 4);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn tools_are_installed_once_for_everything_that_waits_for_them() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let gate = std::sync::Arc::new(tokio::sync::Notify::new());
    fake.book(|book| book.install_gate = Some(std::sync::Arc::clone(&gate)));
    let (service, actor) = launch(dir.path(), &fake);
    let mut events = service.subscribe().await.unwrap().events;
    let tools = service.tools_status().await.unwrap();
    assert!(
        tools
            .components
            .iter()
            .all(|tool| tool.state == ToolState::Missing)
    );

    let first = add_media(&service, "/watch-un", None).await;
    let second = add_media(&service, "/watch-deux", None).await;
    let waiting = until(&service, &first.id, |s| s.status_detail.is_some()).await;
    assert_eq!(
        waiting.status_detail.as_deref(),
        Some("Installation des composants vidéo...")
    );
    let installing = service.tools_status().await.unwrap();
    assert_eq!(installing.components[0].state, ToolState::Installing);
    // Une analyse demandée pendant l'installation l'attend, puis répond.
    let analysis = tokio::spawn({
        let service = service.clone();
        async move {
            service
                .analyze(AnalyzeRequest {
                    url: "https://www.youtube.com/watch?v=abc".to_owned(),
                    scope: AnalysisScope::Single,
                })
                .await
        }
    });
    // Toutes les demandes attendent la même installation, retenue jusqu'ici.
    until(&service, &second.id, |s| s.status_detail.is_some()).await;
    gate.notify_one();
    service.install_tools().await.unwrap();
    let info = analysis.await.unwrap().unwrap();
    assert_eq!(info.title, "Mon clip");

    status(&service, &first.id, DownloadStatus::Completed).await;
    status(&service, &second.id, DownloadStatus::Completed).await;
    assert_eq!(fake.book(|book| book.installs), 1);
    let installed = service.tools_status().await.unwrap();
    assert!(
        installed
            .components
            .iter()
            .all(|tool| tool.state == ToolState::Installed)
    );
    let mut progress = 0;
    while let Ok(event) = events.try_recv() {
        if let BackendEvent::ToolsProgress {
            component, count, ..
        } = event
        {
            assert_eq!(count, 2);
            assert!(["yt-dlp", "Deno"].contains(&component.as_str()));
            progress += 1;
        }
    }
    assert_eq!(progress, 2);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_failed_installation_is_reported_then_retried_with_the_video() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    fake.book(|book| {
        book.install_failures.push_back(InstallFailure {
            kind: ErrorKind::Connection,
            message: "Téléchargement de yt-dlp impossible : vérifiez votre connexion Internet."
                .to_owned(),
        });
    });
    let (service, actor) = launch(dir.path(), &fake);
    let added = add_media(&service, "/watch-ok", None).await;
    let error = service.install_tools().await.unwrap_err();
    assert_eq!(error.code, ErrorCode::ToolsMissing);
    assert!(
        error
            .message
            .starts_with("Téléchargement de yt-dlp impossible")
    );
    // Coupure réseau : la vidéo est retentée, ce qui relance l'installation.
    status(&service, &added.id, DownloadStatus::Retrying).await;
    status(&service, &added.id, DownloadStatus::Completed).await;
    assert_eq!(fake.book(|book| book.installs), 2);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn analyses_are_answered_from_the_cache_and_errors_are_explained() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    let (service, actor) = launch(dir.path(), &fake);
    let request = |path: &str, scope| AnalyzeRequest {
        url: format!("https://www.youtube.com{path}"),
        scope,
    };

    let info = service
        .analyze(request("/watch?v=abc", AnalysisScope::Single))
        .await
        .unwrap();
    assert_eq!(info.title, "Mon clip");
    assert_eq!(info.site, "www.youtube.com");
    assert_eq!(info.duration_seconds, Some(61));
    let first = info.qualities.first().unwrap();
    assert_eq!(first.quality, MediaQuality::Best);
    assert_eq!(first.label, "Meilleure qualité disponible");
    assert_eq!(first.estimated_bytes, Some(3000));
    // 1080p au plus : rien au-dessus ; puis l'audio seul.
    assert!(
        info.qualities
            .iter()
            .all(|q| q.quality != MediaQuality::P1440)
    );
    assert_eq!(info.qualities.last().unwrap().quality, MediaQuality::M4a);
    let again = service
        .analyze(request("/watch?v=abc", AnalysisScope::Single))
        .await
        .unwrap();
    assert_eq!(again, info);
    assert_eq!(
        fake.book(|book| book.analyses),
        1,
        "seconde réponse du cache"
    );

    let playlist = service
        .analyze(request("/playlist?list=x", AnalysisScope::Playlist))
        .await
        .unwrap()
        .playlist
        .unwrap();
    assert_eq!(playlist.title, "Ma playlist");
    assert_eq!(playlist.entries.len(), 2);
    assert_eq!(playlist.entries[1].index, 2);

    let error = service
        .analyze(request("/watch-indisponible", AnalysisScope::Single))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert!(error.message.starts_with("Vidéo indisponible"), "{error:?}");
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn the_first_analysis_of_a_session_gets_a_longer_delay() {
    // Recette Windows 11 : juste après l'installation, la première analyse a dépassé 2 min
    // (programmes neufs examinés par l'antivirus), la suivante a pris moins de 30 s.
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    let (service, actor) = launch(dir.path(), &fake);
    let analyze = |path: &str| {
        service.analyze(AnalyzeRequest {
            url: format!("https://www.youtube.com{path}"),
            scope: AnalysisScope::Single,
        })
    };
    analyze("/watch-indisponible").await.unwrap_err();
    analyze("/watch?v=abc").await.unwrap();
    analyze("/watch?v=def").await.unwrap();
    assert_eq!(
        fake.book(|book| book.analysis_timeouts.clone()),
        [
            Duration::from_mins(5),
            Duration::from_mins(5),
            Duration::from_mins(2)
        ],
        "long jusqu'à la première analyse réussie, habituel ensuite"
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn the_command_line_refuses_videos_clearly() {
    // Exécuteur réel sans dossier d'outils : comme `tresse-cli`.
    let dir = tempfile::tempdir().unwrap();
    let (service, actor, _) = super::start(&super::tests::config(dir.path())).unwrap();
    let actor = tokio::spawn(actor);
    let error = service
        .add_media(AddMediaRequest {
            url: "https://www.youtube.com/watch?v=abc".to_owned(),
            save_dir: None,
            options: options(None),
            start_mode: StartMode::Now,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Unavailable);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_09_a_video_page_is_analysed_in_advance_and_a_click_joins_it() {
    let dir = tempfile::tempdir().unwrap();
    let fake = ready_fake();
    let (service, actor) = launch(dir.path(), &fake);
    let url = "https://www.youtube.com/watch?v=avance".to_owned();
    let request = || AnalyzeRequest {
        url: url.clone(),
        scope: AnalysisScope::Single,
    };
    service.prepare(url.clone()).await.unwrap();
    // Clic pendant l'analyse anticipée : la même analyse sert, aucune seconde n'est lancée.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let info = service.analyze(request()).await.unwrap();
    assert_eq!(info.title, "Mon clip");
    assert_eq!(fake.book(|book| book.analyses), 1);
    // Plus tard : depuis le cache ; une analyse anticipée de plus ne relance rien.
    service.prepare(url.clone()).await.unwrap();
    assert_eq!(service.analyze(request()).await.unwrap(), info);
    assert_eq!(fake.book(|book| book.analyses), 1);

    // Jamais vers le réseau local (T31).
    service
        .prepare("http://192.168.1.1/video.mp4".to_owned())
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(fake.book(|book| book.analyses), 1);

    // Cookies réglés : l'analyse anticipée (sans cookies) ne sert pas le clic, qui en veut.
    let mut settings = service.settings().await.unwrap();
    settings.cookies_from_browser = Some(tresse_api::CookieBrowser::Firefox);
    service
        .update_settings(tresse_api::UpdateSettingsRequest { settings })
        .await
        .unwrap();
    let other = "https://www.youtube.com/watch?v=avec-cookies".to_owned();
    service.prepare(other.clone()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    service
        .analyze(AnalyzeRequest {
            url: other,
            scope: AnalysisScope::Single,
        })
        .await
        .unwrap();
    assert_eq!(fake.book(|book| book.analyses), 3);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn an_analysis_in_advance_never_installs_the_tools() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let (service, actor) = launch(dir.path(), &fake);
    service
        .prepare("https://www.youtube.com/watch?v=sans-outils".to_owned())
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(fake.book(|book| (book.analyses, book.installs)), (0, 0));
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}
