//! `FileName::sanitize` sur des octets quelconques : jamais de panique, toujours un nom valide,
//! idempotent (`docs/03-methodologie.md`, 6.6 et 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_core::FileName;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let name = FileName::sanitize(&text);
    assert_eq!(FileName::new(name.as_str()).as_ref(), Ok(&name));
    assert_eq!(FileName::sanitize(name.as_str()), name);
    assert_ne!(name.as_str(), "", "nom vide");
});
