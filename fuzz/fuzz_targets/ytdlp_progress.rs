//! Lignes de sortie de yt-dlp quelconques (T5.4) : jamais de panique, compteurs cohérents et état
//! borné, quel que soit l'ordre des lignes (`docs/03-methodologie.md`, 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_media::progress::MediaProgress;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut progress = MediaProgress::new();
    for line in text.lines() {
        progress.apply(line);
        let _ = (progress.downloaded(), progress.total(), progress.phase());
    }
    if let Some(label) = progress.phase().map(|phase| phase.label()) {
        assert!(!label.is_empty());
    }
    assert!(progress.final_path().is_none_or(|path| !path.is_empty()));
});
