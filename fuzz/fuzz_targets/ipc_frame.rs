//! Canal local (ADR-0006) : un pair qui ne connaît pas le secret n'est jamais accepté (bonjour,
//! défi et preuve quelconques) ; une trame encodée se relit à l'identique, même lue par morceaux
//! (`docs/03-methodologie.md`, 9.4).
#![no_main]

use std::io::Read;

use libfuzzer_sys::fuzz_target;
use tresse_ipc::{
    CHALLENGE_LEN, ClientHello, HELLO_LEN, MAX_REPLY, PROOF_LEN, SECRET_LEN, Secret,
    ServerChallenge, encode_frame, read_frame,
};

/// Rend les octets par morceaux de 1 à `max` octets.
struct Chunked<'a> {
    data: &'a [u8],
    step: usize,
    max: usize,
}

impl Read for Chunked<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.data.len().min(buf.len()).min(self.step);
        let (head, tail) = self.data.split_at(n);
        if let Some(target) = buf.get_mut(..n) {
            target.copy_from_slice(head);
        }
        self.data = tail;
        self.step = self.step % self.max + 1;
        Ok(n)
    }
}

fuzz_target!(|data: &[u8]| {
    let secret = Secret::from_bytes([7; SECRET_LEN]);
    // Serveur : bonjour et preuve d'un client qui ignore le secret (le défi du serveur est neuf).
    let hello = data.get(..HELLO_LEN).and_then(|b| <[u8; HELLO_LEN]>::try_from(b).ok());
    let proof = data
        .get(HELLO_LEN..HELLO_LEN + PROOF_LEN)
        .and_then(|b| <[u8; PROOF_LEN]>::try_from(b).ok());
    if let (Some(hello), Some(proof)) = (hello, proof)
        && let Ok((challenge, _)) = ServerChallenge::answer(&secret, &hello)
    {
        assert!(challenge.verify(&secret, &proof).is_err(), "preuve forgée acceptée");
    }
    // Client : réponse d'un serveur qui ignore le secret (le bonjour du client est neuf).
    if let Some(answer) = data
        .get(..CHALLENGE_LEN)
        .and_then(|b| <[u8; CHALLENGE_LEN]>::try_from(b).ok())
        && let Ok((client, _)) = ClientHello::start()
    {
        assert!(client.finish(&secret, &answer).is_err(), "serveur imposteur accepté");
    }
    // Trame : encodée, puis relue par morceaux à l'identique, puis fin propre du flux.
    if let Ok(frame) = encode_frame(data, MAX_REPLY) {
        let mut reader = Chunked {
            data: &frame,
            step: 1,
            max: data.len() % 9 + 1,
        };
        assert_eq!(read_frame(&mut reader, MAX_REPLY).ok().flatten().as_deref(), Some(data));
        assert!(matches!(read_frame(&mut reader, MAX_REPLY), Ok(None)));
    }
});
