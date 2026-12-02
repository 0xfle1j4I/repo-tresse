//! Requête JSON reçue par l'application (BRW-03, NEW-08) : jamais de panique ; une requête acceptée
//! est déjà normalisée (réécrite puis relue, elle reste la même) (`docs/03-methodologie.md`, 9.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tresse_ipc::{BrowserRequest, MAX_REQUEST};

fuzz_target!(|data: &[u8]| {
    let Ok(request) = BrowserRequest::parse(data) else {
        return;
    };
    let _ = request.headers();
    let _ = request.spares_the_application();
    let again = serde_json::to_vec(&request).expect("une requête se réécrit toujours");
    if again.len() <= MAX_REQUEST {
        assert_eq!(BrowserRequest::parse(&again).ok().as_ref(), Some(&request));
    }
});
