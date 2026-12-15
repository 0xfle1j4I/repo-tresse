//! Nouvelles versions dans la file (NEW-29), en temps simulé, avec le faux exécuteur : la liste
//! des versions publiées est une réponse préparée.

use std::time::Duration;

use tokio::sync::broadcast::Receiver;
use tresse_api::{BackendEvent, CheckUpdateRequest, ErrorCode, UpdateSettingsRequest};

use super::tests::{Fake, launch};
use crate::ServiceHandle;

const FEED: &str = r#"[
    {"tag_name": "v9.1.0-beta.1", "prerelease": true, "draft": false},
    {"tag_name": "v9.0.0", "prerelease": false, "draft": false}
]"#;

fn requests(fake: &Fake) -> usize {
    fake.book(|book| book.feed_requests)
}

/// Prochaine annonce de version, dans le temps simulé : par pas de 50 ms, comme `until` (un long
/// délai unique serait atteint d'un coup pendant que la base écrit sur son fil). Chaque pas fait
/// aussi un aller-retour avec l'acteur, comme `until` : l'acteur attend l'écriture de la base avant
/// d'annoncer, et l'horloge simulée ne file pas pendant ce temps (sans lui, la CI chargée épuisait
/// les 20 000 pas avant la fin de l'écriture : "aucune nouvelle version annoncée", 2026-12-15).
async fn announced(service: &ServiceHandle, events: &mut Receiver<BackendEvent>) -> (String, bool) {
    for _ in 0..20_000 {
        while let Ok(event) = events.try_recv() {
            if let BackendEvent::UpdateAvailable { update } = event {
                return (update.version, update.test);
            }
        }
        service.settings().await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("aucune nouvelle version annoncée");
}

async fn set(service: &ServiceHandle, check_updates: bool, test_versions: bool) {
    let mut settings = service.settings().await.unwrap();
    settings.check_updates = check_updates;
    settings.test_versions = test_versions;
    service
        .update_settings(UpdateSettingsRequest { settings })
        .await
        .unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_29_a_newer_release_is_announced_at_most_once_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    fake.book(|book| book.feed = Some(Ok(FEED.to_owned())));
    let (service, actor) = launch(dir.path(), &fake);
    let mut events = service.subscribe().await.unwrap().events;

    // Rien au démarrage ; une minute plus tard, la version stable seulement (réglages par défaut).
    assert_eq!(requests(&fake), 0);
    assert_eq!(
        announced(&service, &mut events).await,
        ("9.0.0".to_owned(), false)
    );
    assert_eq!(requests(&fake), 1);
    let status = service
        .check_update(CheckUpdateRequest { now: false })
        .await
        .unwrap();
    assert_eq!(status.current, env!("CARGO_PKG_VERSION"));
    assert!(status.checked_at.is_some());
    assert_eq!(
        status.available.map(|a| a.version).as_deref(),
        Some("9.0.0")
    );

    // Redémarrage : le résultat est gardé, pas de nouvelle interrogation avant 24 h.
    service.shutdown().await.unwrap();
    actor.await.unwrap();
    let (service, actor) = launch(dir.path(), &fake);
    let kept = service
        .check_update(CheckUpdateRequest { now: false })
        .await
        .unwrap();
    assert_eq!(kept.available.map(|a| a.version).as_deref(), Some("9.0.0"));
    tokio::time::sleep(Duration::from_mins(10)).await;
    assert_eq!(requests(&fake), 1);

    // Versions de test demandées : l'autre canal est interrogé une minute plus tard.
    let mut events = service.subscribe().await.unwrap().events;
    set(&service, true, true).await;
    assert_eq!(
        announced(&service, &mut events).await,
        ("9.1.0-beta.1".to_owned(), true)
    );
    assert_eq!(requests(&fake), 2);

    // Recherche coupée : plus rien d'automatique, la demande explicite reste possible.
    set(&service, false, true).await;
    tokio::time::sleep(Duration::from_hours(48)).await;
    assert_eq!(requests(&fake), 2);
    let now = service
        .check_update(CheckUpdateRequest { now: true })
        .await
        .unwrap();
    assert_eq!(requests(&fake), 3);
    assert_eq!(
        now.available.map(|a| (a.version, a.test)),
        Some(("9.1.0-beta.1".to_owned(), true))
    );
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn new_29_an_unreachable_or_unreadable_list_is_reported_and_retried() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    fake.book(|book| book.feed = Some(Err(503)));
    let (service, actor) = launch(dir.path(), &fake);
    // L'acteur ne lit ses commandes qu'une fois l'état relu : après cette réponse, la vérification
    // automatique est planifiée (un long `sleep` d'abord s'écoulerait pendant la lecture de la base).
    let before = service
        .check_update(CheckUpdateRequest { now: false })
        .await
        .unwrap();
    assert_eq!(before.checked_at, None);

    // Échec de la vérification automatique : nouvel essai une heure plus tard, pas avant.
    tokio::time::sleep(Duration::from_secs(61)).await;
    assert_eq!(requests(&fake), 1);
    tokio::time::sleep(Duration::from_mins(30)).await;
    assert_eq!(requests(&fake), 1);
    tokio::time::sleep(Duration::from_mins(31)).await;
    assert_eq!(requests(&fake), 2);

    // Demande explicite : l'échec est dit, comme une réponse illisible (limite de l'API...).
    let error = service
        .check_update(CheckUpdateRequest { now: true })
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Unavailable);
    fake.book(|book| book.feed = Some(Ok("{\"message\": \"API rate limit\"}".to_owned())));
    assert!(
        service
            .check_update(CheckUpdateRequest { now: true })
            .await
            .is_err()
    );
    fake.book(|book| book.feed = Some(Ok("[]".to_owned())));
    assert_eq!(requests(&fake), 4);
    let status = service
        .check_update(CheckUpdateRequest { now: true })
        .await
        .unwrap();
    assert_eq!(requests(&fake), 5);
    assert!(status.checked_at.is_some());
    assert_eq!(status.available, None);
    service.shutdown().await.unwrap();
    actor.await.unwrap();
}
