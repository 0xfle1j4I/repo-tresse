//! Réponse JSON de `yt-dlp -J` quelconque (T5.5) : jamais de panique, textes sans caractère de
//! contrôle, estimations calculées sans débordement (`docs/03-methodologie.md`, 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_core::{Compatibility, HttpUrl};
use tresse_media::info::Analysis;

fuzz_target!(|data: &[u8]| {
    let Ok(requested) = HttpUrl::parse("https://exemple.org/video") else {
        return;
    };
    let text = String::from_utf8_lossy(data);
    if let Ok(info) = Analysis::parse(&text, &requested) {
        assert!(!info.title.chars().any(char::is_control));
        for compatibility in [Compatibility::Compatible, Compatibility::BestQuality] {
            let _ = info.offers(compatibility);
        }
    }
});
