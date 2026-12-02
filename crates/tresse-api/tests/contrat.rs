//! Le contrat Rust correspond aux exemples de `docs/06-contrat-backend-frontend.md`.

use serde_json::{Value, json};
use tresse_api::{
    AddRequest, ApiError, BackendEvent, Category, DownloadSnapshot, DownloadStatus, ErrorCode,
    MediaQuality,
};
use ts_rs::TS;

/// Désérialise puis resérialise : le JSON doit revenir identique (aucun champ perdu ni ajouté).
fn round_trip<T: serde::de::DeserializeOwned + serde::Serialize>(
    value: &Value,
) -> serde_json::Result<Value> {
    let typed: T = serde_json::from_value(value.clone())?;
    serde_json::to_value(&typed)
}

#[test]
fn snapshot_example_of_the_contract_round_trips() {
    let example = json!({
      "id": "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33",
      "displayName": "debian-13-amd64-DVD-1.iso",
      "sourceHost": "cdimage.debian.org",
      "unencrypted": false,
      "localNetwork": false,
      "kind": "file",
      "category": "archives",
      "status": "downloading",
      "saveDir": "/home/exemple/Téléchargements/Tresse/Archives",
      "fileName": "debian-13-amd64-DVD-1.iso",
      "totalBytes": 4_187_593_113_u64,
      "downloadedBytes": 2_899_102_924_u64,
      "speedBytesPerSecond": 50_541_363,
      "etaSeconds": 25,
      "resumable": true,
      "segments": [
        { "start": 0, "end": 523_449_138, "downloaded": 523_449_139, "connection": 1 },
        { "start": 523_449_139, "end": 1_046_898_277_u64, "downloaded": 481_573_208, "connection": 2 }
      ],
      "createdAt": "2026-11-30T14:05:00Z"
    });
    assert_eq!(round_trip::<DownloadSnapshot>(&example).unwrap(), example);
    let typed: DownloadSnapshot = serde_json::from_value(example).unwrap();
    assert_eq!(typed.status, DownloadStatus::Downloading);
    // Une image disque est une archive (liste d'IDM-REA), pas un programme.
    assert_eq!(typed.category, Category::Archives);
}

#[test]
fn a_snapshot_without_the_address_notices_still_reads() {
    // Ajout compatible : un instantané d'avant `unencrypted` / `localNetwork` se lit, sans avis.
    let older = json!({
      "id": "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33",
      "displayName": "f.zip",
      "sourceHost": "exemple.org",
      "kind": "file",
      "category": "archives",
      "status": "queued",
      "saveDir": "/tmp",
      "downloadedBytes": 0,
      "resumable": true,
      "createdAt": "2026-11-30T14:05:00Z"
    });
    let typed: DownloadSnapshot = serde_json::from_value(older).unwrap();
    assert!(!typed.unencrypted && !typed.local_network);
}

#[test]
fn failure_event_example_round_trips() {
    let example = json!({
      "type": "downloadFailed",
      "id": "c1d2e3f4-0000-4000-8000-000000000042",
      "failure": {
        "kind": "forbidden",
        "message": "Le serveur renvoie maintenant une page web au lieu du fichier : le lien a sans doute expiré.",
        "attempts": 3,
        "keptBytes": 18_874_368
      }
    });
    assert_eq!(round_trip::<BackendEvent>(&example).unwrap(), example);
}

#[test]
fn error_example_round_trips() {
    let example = json!({
        "code": "invalidInput",
        "message": "Seules les adresses http et https sont prises en charge.",
        "fields": ["url"]
    });
    assert_eq!(round_trip::<ApiError>(&example).unwrap(), example);
    let typed: ApiError = serde_json::from_value(example).unwrap();
    assert_eq!(typed.code, ErrorCode::InvalidInput);
}

#[test]
fn unit_event_and_numeric_quality_use_the_documented_spelling() {
    assert_eq!(
        serde_json::to_value(BackendEvent::ActivateRequested).unwrap(),
        json!({ "type": "activateRequested" })
    );
    assert_eq!(
        serde_json::to_value(MediaQuality::P2160).unwrap(),
        json!("2160")
    );
    assert_eq!(
        serde_json::to_value(MediaQuality::Mp3).unwrap(),
        json!("mp3")
    );
}

#[test]
fn requests_refuse_unknown_fields() {
    let with_extra =
        json!({ "url": "https://exemple.org/f.zip", "startMode": "now", "admin": true });
    assert!(serde_json::from_value::<AddRequest>(with_extra).is_err());
    let ok = json!({ "url": "https://exemple.org/f.zip", "startMode": "paused" });
    assert!(serde_json::from_value::<AddRequest>(ok).is_ok());
}

#[test]
fn typescript_uses_numbers_and_optional_fields() {
    let cfg = ts_rs::Config::new().with_large_int("number");
    let snapshot = DownloadSnapshot::export_to_string(&cfg).unwrap();
    assert!(snapshot.contains("downloadedBytes: number"), "{snapshot}");
    assert!(snapshot.contains("totalBytes?: number"), "{snapshot}");
    assert!(!snapshot.contains("bigint"), "{snapshot}");
    let events = BackendEvent::export_to_string(&cfg).unwrap();
    assert!(events.contains("\"type\": \"resync\""), "{events}");
    assert!(events.contains("pageTitle?: string"), "{events}");
}
