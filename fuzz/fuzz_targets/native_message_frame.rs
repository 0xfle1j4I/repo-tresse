//! Message natif reçu de Chrome par l'hôte (BRW-03, BRW-04, NEW-08) : trame lue par morceaux de
//! tailles quelconques (comme sur un tube), puis requête validée ; jamais de panique, longueur
//! toujours bornée (`docs/03-methodologie.md`, 9.4).
#![no_main]

use std::io::Read;

use libfuzzer_sys::fuzz_target;
use tresse_ipc::{BrowserRequest, MAX_LINKS_REQUEST, read_frame};

/// Rend les octets par morceaux de 1 à 7 octets.
struct Chunked<'a> {
    data: &'a [u8],
    step: usize,
}

impl Read for Chunked<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.data.len().min(buf.len()).min(self.step);
        let (head, tail) = self.data.split_at(n);
        if let Some(target) = buf.get_mut(..n) {
            target.copy_from_slice(head);
        }
        self.data = tail;
        self.step = self.step % 7 + 1;
        Ok(n)
    }
}

fuzz_target!(|data: &[u8]| {
    let mut reader = Chunked { data, step: 1 };
    match read_frame(&mut reader, MAX_LINKS_REQUEST) {
        Ok(Some(body)) => {
            assert!(body.len() <= MAX_LINKS_REQUEST);
            assert!(body.len() + 4 <= data.len(), "trame plus longue que les octets reçus");
            if let Ok(request) = BrowserRequest::parse(&body) {
                let _ = request.headers();
                let _ = request.spares_the_application();
            }
        }
        Ok(None) => assert!(data.is_empty(), "flux non vide pris pour une fermeture"),
        Err(_) => {}
    }
});
