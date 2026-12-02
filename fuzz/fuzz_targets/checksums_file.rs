//! Fichier d'empreintes (`SHA2-256SUMS` de yt-dlp, ADR-0007) : jamais de panique ; une empreinte
//! trouvée figure bien dans le texte ; une empreinte relue s'écrit en minuscules à l'identique
//! (`docs/03-methodologie.md`, 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_media::checksums::{Sha256, find};

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let lower = text.to_ascii_lowercase();
    for asset in ["yt-dlp_linux", "yt-dlp.exe", "deno-x86_64-unknown-linux-gnu.zip"] {
        if let Some(sha) = find(&text, asset) {
            let hex = sha.to_string();
            assert_eq!(hex.len(), 64);
            assert!(lower.contains(&hex), "empreinte absente du texte");
            assert_eq!(hex.parse::<Sha256>().ok(), Some(sha));
        }
    }
    for token in text.split_whitespace() {
        if let Ok(sha) = token.parse::<Sha256>() {
            assert_eq!(sha.to_string(), token.to_ascii_lowercase());
        }
    }
});
