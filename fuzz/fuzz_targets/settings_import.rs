//! Données d'IDM-REA (T1.7) : `downloads.json`, puis `settings.json` après un octet 0xFF (absent de
//! tout texte UTF-8). Jamais de panique ; aucun téléchargement importé n'est actif (il revient en
//! pause) ; les réglages lus se normalisent toujours (`docs/03-methodologie.md`, 9.4).
#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;
use tresse_core::{DownloadState, Machine, SaveDir, Settings};
use tresse_store::parse_idm_rea;

fuzz_target!(|data: &[u8]| {
    let mut parts = data.splitn(2, |&byte| byte == 0xFF);
    let downloads = parts.next().map(String::from_utf8_lossy);
    let settings = parts.next().map(String::from_utf8_lossy);
    let import = parse_idm_rea(downloads.as_deref(), settings.as_deref());
    for download in &import.downloads {
        assert!(
            !matches!(
                download.state,
                DownloadState::PendingConfirmation
                    | DownloadState::Queued
                    | DownloadState::Connecting
                    | DownloadState::Downloading
                    | DownloadState::Retrying(_)
            ),
            "téléchargement actif après import : {:?}",
            download.state
        );
    }
    if let (Some(raw), Ok(user_downloads)) = (&import.settings, SaveDir::new("/home/essai/Téléchargements")) {
        let exists = |_: &Path| false;
        let machine = Machine {
            user_downloads: &user_downloads,
            folder_exists: &exists,
        };
        let _ = Settings::normalize(raw, &machine);
    }
});
