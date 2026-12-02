//! Analyse de `Content-Disposition` sur des octets quelconques : jamais de panique, et un nom
//! proposé donne toujours un nom de fichier valide une fois nettoyé (`docs/03-methodologie.md`, 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_core::FileName;
use tresse_core::content_disposition::{last_path_segment, parse};

fuzz_target!(|data: &[u8]| {
    let header = String::from_utf8_lossy(data);
    if let Some(name) = parse(&header).and_then(|parsed| parsed.file_name) {
        let file = FileName::sanitize(&name);
        assert_eq!(FileName::new(file.as_str()).as_ref(), Ok(&file));
    }
    let _ = last_path_segment(&header);
});
