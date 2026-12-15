//! Comportement de la simulation, en temps simulé (`start_paused` : aucune attente réelle).

use std::time::Duration;

use tokio::sync::broadcast;
use tresse_api::{
    AddRequest, BackendEvent, Category, ClassifyRequest, ConfirmRequest, DownloadId,
    DownloadSnapshot, DownloadStatus, ErrorCode, FailureKind, IdRequest, LinkKind, ListRequest,
    SimulateRequest, SimulatedRequest, StartMode, UpdateSettingsRequest,
};

use super::{Config, Scenario, start};
use crate::ServiceHandle;

fn launch(scenario: Scenario) -> ServiceHandle {
    let (handle, actor) = start(&Config {
        scenario,
        seed: 7,
        download_root: "/tmp/Tresse".into(),
    });
    tokio::spawn(actor);
    handle
}

fn add(url: &str) -> AddRequest {
    AddRequest {
        url: url.to_owned(),
        save_dir: None,
        file_name: None,
        start_mode: StartMode::Now,
    }
}

/// Attend le premier événement qui satisfait `wanted` (en temps simulé, 10 minutes au plus).
async fn wait_for(
    events: &mut broadcast::Receiver<BackendEvent>,
    wanted: impl Fn(&BackendEvent) -> bool,
) -> BackendEvent {
    tokio::time::timeout(Duration::from_secs(600), async {
        loop {
            match events.recv().await {
                Ok(event) if wanted(&event) => return event,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("canal fermé"),
            }
        }
    })
    .await
    .expect("événement attendu en moins de 10 minutes simulées")
}

fn is_finished(id: &DownloadId) -> impl Fn(&BackendEvent) -> bool + '_ {
    move |event| matches!(event, BackendEvent::DownloadFinished { id: done } if done == id)
}

#[tokio::test(start_paused = true)]
async fn subscription_starts_with_the_demo_list_then_streams_events() {
    let handle = launch(Scenario::Demo);
    let mut subscription = handle.subscribe().await.unwrap();
    assert_eq!(subscription.snapshot.len(), 23);
    let added = handle
        .add(add("https://exemple.org/fichiers/notes.pdf"))
        .await
        .unwrap();
    let event = wait_for(&mut subscription.events, |e| {
        matches!(e, BackendEvent::DownloadAdded { .. })
    })
    .await;
    assert_eq!(event, BackendEvent::DownloadAdded { download: added });
}

#[tokio::test(start_paused = true)]
async fn new_download_runs_to_completion_with_a_full_partition() {
    let handle = launch(Scenario::Empty);
    let mut subscription = handle.subscribe().await.unwrap();
    let added = handle
        .add(add("https://exemple.org/fichiers/rapport.pdf"))
        .await
        .unwrap();
    wait_for(&mut subscription.events, is_finished(&added.id)).await;
    let done = handle.get(IdRequest { id: added.id }).await.unwrap();
    assert_eq!(done.status, DownloadStatus::Completed);
    assert_eq!(Some(done.downloaded_bytes), done.total_bytes);
    assert!(done.completed_at.is_some());
    assert_partition(&done);
}

/// Les segments couvrent exactement le fichier, sans trou ni chevauchement (découpages compris).
fn assert_partition(snapshot: &DownloadSnapshot) {
    let segments = snapshot
        .segments
        .as_deref()
        .expect("segments d'un fichier direct");
    let total = snapshot.total_bytes.expect("taille connue");
    let mut next = 0;
    for segment in segments {
        assert_eq!(segment.start, next, "trou ou chevauchement : {segments:?}");
        assert!(segment.downloaded <= segment.end - segment.start + 1);
        next = segment.end + 1;
    }
    assert_eq!(next, total);
}

#[tokio::test(start_paused = true)]
async fn queue_never_exceeds_the_concurrency_limit() {
    let handle = launch(Scenario::Empty);
    let mut settings = handle.settings().await.unwrap();
    settings.max_concurrent_downloads = 2;
    handle
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    for name in ["a.iso", "b.iso", "c.iso", "d.iso"] {
        handle
            .add(add(&format!("https://exemple.org/{name}")))
            .await
            .unwrap();
    }
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let page = handle
            .list(ListRequest {
                filter: None,
                offset: None,
                limit: None,
            })
            .await
            .unwrap();
        let running = page
            .items
            .iter()
            .filter(|d| {
                matches!(
                    d.status,
                    DownloadStatus::Connecting | DownloadStatus::Downloading
                )
            })
            .count();
        assert!(running <= 2, "{running} téléchargements simultanés");
    }
}

#[tokio::test(start_paused = true)]
async fn pause_keeps_progress_and_start_resumes() {
    let handle = launch(Scenario::Empty);
    let added = handle
        .add(add("https://exemple.org/gros.iso"))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let paused = handle
        .pause(IdRequest {
            id: added.id.clone(),
        })
        .await
        .unwrap();
    assert_eq!(paused.status, DownloadStatus::Paused);
    assert!(paused.downloaded_bytes > 0);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let still = handle
        .get(IdRequest {
            id: added.id.clone(),
        })
        .await
        .unwrap();
    assert_eq!(
        still.downloaded_bytes, paused.downloaded_bytes,
        "rien ne bouge en pause"
    );
    handle
        .start(IdRequest {
            id: added.id.clone(),
        })
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let resumed = handle.get(IdRequest { id: added.id }).await.unwrap();
    assert!(resumed.downloaded_bytes > paused.downloaded_bytes);
}

#[tokio::test(start_paused = true)]
async fn invalid_addresses_are_refused_with_the_field_in_error() {
    let handle = launch(Scenario::Empty);
    for url in [
        "ftp://exemple.org/a.zip",
        "javascript:alert(1)",
        "",
        "https://exemple.org/a b",
    ] {
        let error = handle.add(add(url)).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput, "{url}");
        assert_eq!(error.fields, Some(vec!["url".to_owned()]));
    }
}

#[tokio::test(start_paused = true)]
async fn links_are_classified_with_their_category_and_a_clean_name() {
    let handle = launch(Scenario::Empty);
    let classify = |url: &str| {
        handle.classify(ClassifyRequest {
            url: url.to_owned(),
        })
    };
    let iso = classify("https://miroir.exemple.org/pub/debian-13.iso?jeton=1")
        .await
        .unwrap();
    assert_eq!(iso.kind, LinkKind::File);
    assert_eq!(iso.category, Category::Archives);
    assert_eq!(iso.file_name.as_deref(), Some("debian-13.iso"));
    let video = classify("https://www.youtube.com/watch?v=exemple")
        .await
        .unwrap();
    assert_eq!(video.kind, LinkKind::Media);
    assert_eq!(video.category, Category::Videos);
    let page = classify("https://exemple.org/dossier/").await.unwrap();
    assert_eq!(page.category, Category::Other);
    assert_eq!(page.file_name, None);
    // Usurpation d'extension par un caractère de direction : retiré avant tout affichage.
    let spoof = classify("https://exemple.org/rapport%E2%80%AEfdp.exe")
        .await
        .unwrap();
    assert_eq!(spoof.file_name.as_deref(), Some("rapportfdp.exe"));
    assert_eq!(spoof.category, Category::Programs);
}

#[tokio::test(start_paused = true)]
async fn capture_stays_out_of_the_list_until_confirmed() {
    let handle = launch(Scenario::Empty);
    let mut subscription = handle.subscribe().await.unwrap();
    handle
        .simulate(SimulateRequest {
            kind: SimulatedRequest::Capture,
        })
        .await
        .unwrap();
    let event = wait_for(&mut subscription.events, |e| {
        matches!(e, BackendEvent::CaptureRequested { .. })
    })
    .await;
    let BackendEvent::CaptureRequested { download, .. } = event else {
        unreachable!()
    };
    assert_eq!(download.status, DownloadStatus::PendingConfirmation);
    let empty = handle
        .list(ListRequest {
            filter: None,
            offset: None,
            limit: None,
        })
        .await
        .unwrap();
    assert_eq!(
        empty.total, 0,
        "une capture en attente n'est pas dans la liste"
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    let confirmed = handle
        .confirm(ConfirmRequest {
            id: download.id.clone(),
            save_dir: None,
            file_name: Some("debian.iso".to_owned()),
        })
        .await
        .unwrap();
    assert_eq!(confirmed.file_name.as_deref(), Some("debian.iso"));
    assert!(
        confirmed.downloaded_bytes > 0,
        "le transfert avait commencé avant la confirmation"
    );
    let listed = handle
        .list(ListRequest {
            filter: None,
            offset: None,
            limit: None,
        })
        .await
        .unwrap();
    assert_eq!(listed.total, 1);
}

#[tokio::test(start_paused = true)]
async fn cancelled_capture_disappears() {
    let handle = launch(Scenario::Empty);
    let mut subscription = handle.subscribe().await.unwrap();
    handle
        .simulate(SimulateRequest {
            kind: SimulatedRequest::Capture,
        })
        .await
        .unwrap();
    let BackendEvent::CaptureRequested { download, .. } = wait_for(&mut subscription.events, |e| {
        matches!(e, BackendEvent::CaptureRequested { .. })
    })
    .await
    else {
        unreachable!()
    };
    handle
        .cancel_pending(IdRequest {
            id: download.id.clone(),
        })
        .await
        .unwrap();
    let error = handle.get(IdRequest { id: download.id }).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[tokio::test(start_paused = true)]
async fn expired_link_fails_with_an_explanation_and_keeps_progress() {
    let handle = launch(Scenario::Empty);
    let mut subscription = handle.subscribe().await.unwrap();
    let added = handle
        .add(add("https://exemple.org/expire/archive.zip"))
        .await
        .unwrap();
    let event = wait_for(&mut subscription.events, |e| {
        matches!(e, BackendEvent::DownloadFailed { .. })
    })
    .await;
    let BackendEvent::DownloadFailed { id, failure } = event else {
        unreachable!()
    };
    assert_eq!(id, added.id);
    assert_eq!(failure.kind, FailureKind::Forbidden);
    assert!(failure.message.contains("expiré"));
    assert!(failure.kept_bytes > 0);
}

#[tokio::test(start_paused = true)]
async fn dropped_connection_retries_then_finishes() {
    let handle = launch(Scenario::Empty);
    let mut subscription = handle.subscribe().await.unwrap();
    let added = handle
        .add(add("https://exemple.org/coupure/notes.pdf"))
        .await
        .unwrap();
    let id = added.id.clone();
    wait_for(&mut subscription.events, |e| {
        matches!(e, BackendEvent::DownloadChanged { download } if download.id == id && download.status == DownloadStatus::Retrying)
    })
    .await;
    wait_for(&mut subscription.events, is_finished(&added.id)).await;
}

#[tokio::test(start_paused = true)]
async fn out_of_range_settings_are_refused() {
    let handle = launch(Scenario::Empty);
    let mut settings = handle.settings().await.unwrap();
    settings.connections_per_download = 0;
    let error = handle
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap_err();
    assert_eq!(
        error.fields,
        Some(vec!["connectionsPerDownload".to_owned()])
    );
}

#[tokio::test(start_paused = true)]
async fn speed_limit_slows_down_the_transfer() {
    let handle = launch(Scenario::Empty);
    let mut settings = handle.settings().await.unwrap();
    settings.speed_limit_bytes_per_second = Some(1024 * 1024);
    handle
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    let added = handle
        .add(add("https://exemple.org/limite.iso"))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(10)).await;
    let snapshot = handle.get(IdRequest { id: added.id }).await.unwrap();
    assert!(snapshot.downloaded_bytes > 0);
    assert!(
        snapshot.downloaded_bytes <= 11 * 1024 * 1024,
        "{} octets en 10 s",
        snapshot.downloaded_bytes
    );
}

#[tokio::test(start_paused = true)]
async fn same_name_in_the_same_folder_gets_a_number() {
    let handle = launch(Scenario::Empty);
    let first = handle
        .add(add("https://exemple.org/a/rapport.pdf"))
        .await
        .unwrap();
    let second = handle
        .add(add("https://exemple.org/b/rapport.pdf"))
        .await
        .unwrap();
    assert_eq!(first.file_name.as_deref(), Some("rapport.pdf"));
    assert_eq!(second.file_name.as_deref(), Some("rapport (1).pdf"));
}

/// Nom stable d'un événement ; le `match` complet oblige à revoir ce test quand le contrat gagne
/// un événement.
const fn event_name(event: &BackendEvent) -> &'static str {
    match event {
        BackendEvent::Resync { .. } => "resync",
        BackendEvent::DownloadAdded { .. } => "downloadAdded",
        BackendEvent::DownloadChanged { .. } => "downloadChanged",
        BackendEvent::DownloadRemoved { .. } => "downloadRemoved",
        BackendEvent::Progress { .. } => "progress",
        BackendEvent::DownloadFinished { .. } => "downloadFinished",
        BackendEvent::DownloadFailed { .. } => "downloadFailed",
        BackendEvent::CaptureRequested { .. } => "captureRequested",
        BackendEvent::MediaRequested { .. } => "mediaRequested",
        BackendEvent::LinksRequested { .. } => "linksRequested",
        BackendEvent::ActivateRequested => "activateRequested",
        BackendEvent::ClipboardLink { .. } => "clipboardLink",
        BackendEvent::ToolsProgress { .. } => "toolsProgress",
        BackendEvent::SettingsChanged { .. } => "settingsChanged",
        BackendEvent::ScheduleChanged { .. } => "scheduleChanged",
        BackendEvent::UpdateAvailable { .. } => "updateAvailable",
    }
}

#[tokio::test(start_paused = true)]
async fn every_service_event_of_the_contract_is_replayed() {
    // `resync` vient de la couche de bureau (abonné en retard), `activateRequested` de l'instance
    // unique (phase 7) et `updateAvailable` des versions publiées, que la simulation n'interroge
    // jamais (NEW-29) : tous les autres sont produits par le service.
    let expected = [
        "downloadAdded",
        "downloadChanged",
        "downloadRemoved",
        "progress",
        "downloadFinished",
        "downloadFailed",
        "captureRequested",
        "mediaRequested",
        "linksRequested",
        "toolsProgress",
        "settingsChanged",
        "scheduleChanged",
        "clipboardLink",
    ];
    let service = launch(Scenario::Empty);
    let mut events = service.subscribe().await.unwrap().events;
    let done = service.add(add("https://exemple.org/a.zip")).await.unwrap();
    service
        .add(add("https://exemple.org/introuvable.zip"))
        .await
        .unwrap();
    for kind in [
        SimulatedRequest::Capture,
        SimulatedRequest::Media,
        SimulatedRequest::Links,
    ] {
        service.simulate(SimulateRequest { kind }).await.unwrap();
    }
    service.install_tools().await.unwrap();
    service
        .clipboard_text("https://exemple.org/copie.zip".to_owned())
        .await
        .unwrap();
    let settings = service.settings().await.unwrap();
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
    service
        .set_schedule(tresse_api::ScheduleRequest { at: None })
        .await
        .unwrap();
    let mut seen = std::collections::BTreeSet::new();
    let mut removed = false;
    tokio::time::timeout(Duration::from_secs(600), async {
        while !expected.iter().all(|name| seen.contains(name)) {
            match events.recv().await {
                Ok(event) => {
                    if !removed && is_finished(&done.id)(&event) {
                        removed = true;
                        service
                            .remove(tresse_api::RemoveRequest {
                                id: done.id.clone(),
                                files: tresse_api::RemoveFiles::Keep,
                            })
                            .await
                            .unwrap();
                    }
                    seen.insert(event_name(&event));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("canal fermé"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("événements vus : {seen:?}"));
}
