//! Poignée de main mutuelle (ADR-0006, NEW-10), en calculs purs : les deux bouts du canal font leurs
//! entrées-sorties autour (client bloquant ici, serveur asynchrone dans `tresse-service`).
//!
//! 1. client -> serveur : `TRS1` + nonce du client (36 octets) ;
//! 2. serveur -> client : nonce du serveur + HMAC(secret, "serveur" | nonces) (64 octets) ;
//! 3. le client vérifie la preuve du serveur ; fausse, il s'arrête sans rien envoyer d'autre ;
//! 4. client -> serveur : HMAC(secret, "client" | nonces) (32 octets), vérifiée par le serveur.
//!
//! Les étiquettes empêchent de renvoyer une preuve à son auteur ; les comparaisons de preuves se font
//! en temps constant (`Mac::verify_slice`).

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::{IpcError, Secret};

const MAGIC: [u8; 4] = *b"TRS1";
const NONCE_LEN: usize = 32;
const MAC_LEN: usize = 32;
/// Premier message du client.
pub const HELLO_LEN: usize = MAGIC.len() + NONCE_LEN;
/// Réponse du serveur.
pub const CHALLENGE_LEN: usize = NONCE_LEN + MAC_LEN;
/// Preuve du client.
pub const PROOF_LEN: usize = MAC_LEN;

type HmacSha256 = Hmac<Sha256>;

fn mac(
    secret: &Secret,
    label: &[u8],
    client: &[u8],
    server: &[u8],
) -> Result<HmacSha256, IpcError> {
    // HMAC accepte toute longueur de clé : l'erreur ne peut pas arriver, elle est quand même propagée.
    let mut mac =
        <HmacSha256 as KeyInit>::new_from_slice(secret.key()).map_err(|_| IpcError::Secret)?;
    mac.update(label);
    mac.update(client);
    mac.update(server);
    Ok(mac)
}

fn nonce() -> Result<[u8; NONCE_LEN], IpcError> {
    let mut bytes = [0_u8; NONCE_LEN];
    getrandom::fill(&mut bytes).map_err(|_| IpcError::Secret)?;
    Ok(bytes)
}

/// Côté client, entre le premier message et la preuve.
#[derive(Debug)]
pub struct ClientHello {
    nonce: [u8; NONCE_LEN],
}

impl ClientHello {
    /// Premier message à envoyer.
    pub fn start() -> Result<(Self, [u8; HELLO_LEN]), IpcError> {
        let nonce = nonce()?;
        let mut hello = [0_u8; HELLO_LEN];
        let (magic, rest) = hello.split_at_mut(MAGIC.len());
        magic.copy_from_slice(&MAGIC);
        rest.copy_from_slice(&nonce);
        Ok((Self { nonce }, hello))
    }

    /// Vérifie la réponse du serveur ; renvoie la preuve du client. Un serveur qui ne connaît pas
    /// le secret est refusé : le client ne lui envoie plus rien.
    pub fn finish(
        &self,
        secret: &Secret,
        challenge: &[u8; CHALLENGE_LEN],
    ) -> Result<[u8; PROOF_LEN], IpcError> {
        let (server_nonce, server_mac) = challenge.split_at(NONCE_LEN);
        mac(secret, b"tresse serveur", &self.nonce, server_nonce)?
            .verify_slice(server_mac)
            .map_err(|_| IpcError::ImpostorServer)?;
        let proof = mac(secret, b"tresse client", &self.nonce, server_nonce)?.finalize();
        let mut bytes = [0_u8; PROOF_LEN];
        bytes.copy_from_slice(&proof.into_bytes());
        Ok(bytes)
    }
}

/// Côté serveur, entre la réponse et la vérification de la preuve du client.
#[derive(Debug)]
pub struct ServerChallenge {
    client_nonce: [u8; NONCE_LEN],
    server_nonce: [u8; NONCE_LEN],
}

impl ServerChallenge {
    /// Répond au premier message du client.
    pub fn answer(
        secret: &Secret,
        hello: &[u8; HELLO_LEN],
    ) -> Result<(Self, [u8; CHALLENGE_LEN]), IpcError> {
        let (magic, client) = hello.split_at(MAGIC.len());
        if magic != MAGIC {
            return Err(IpcError::UnknownProtocol);
        }
        let mut client_nonce = [0_u8; NONCE_LEN];
        client_nonce.copy_from_slice(client);
        let server_nonce = nonce()?;
        let proof = mac(secret, b"tresse serveur", &client_nonce, &server_nonce)?.finalize();
        let mut challenge = [0_u8; CHALLENGE_LEN];
        let (nonce_part, mac_part) = challenge.split_at_mut(NONCE_LEN);
        nonce_part.copy_from_slice(&server_nonce);
        mac_part.copy_from_slice(&proof.into_bytes());
        Ok((
            Self {
                client_nonce,
                server_nonce,
            },
            challenge,
        ))
    }

    /// Vérifie la preuve du client.
    pub fn verify(&self, secret: &Secret, proof: &[u8; PROOF_LEN]) -> Result<(), IpcError> {
        mac(
            secret,
            b"tresse client",
            &self.client_nonce,
            &self.server_nonce,
        )?
        .verify_slice(proof)
        .map_err(|_| IpcError::ImpostorClient)
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientHello, ServerChallenge};
    use crate::{IpcError, Secret};

    #[test]
    fn new_10_both_sides_prove_they_know_the_secret() {
        let secret = Secret::from_bytes([7; 32]);
        let (client, hello) = ClientHello::start().unwrap();
        let (server, challenge) = ServerChallenge::answer(&secret, &hello).unwrap();
        let proof = client.finish(&secret, &challenge).unwrap();
        server.verify(&secret, &proof).unwrap();
    }

    #[test]
    fn new_10_an_impostor_server_gets_nothing_and_an_impostor_client_is_refused() {
        let secret = Secret::from_bytes([7; 32]);
        let other = Secret::from_bytes([8; 32]);
        let (client, hello) = ClientHello::start().unwrap();
        // Serveur sans le bon secret : le client refuse avant d'envoyer sa preuve.
        let (_, forged) = ServerChallenge::answer(&other, &hello).unwrap();
        assert!(matches!(
            client.finish(&secret, &forged),
            Err(IpcError::ImpostorServer)
        ));
        // Client sans le bon secret : le serveur refuse sa preuve.
        let (server, challenge) = ServerChallenge::answer(&secret, &hello).unwrap();
        let wrong = client.finish(&secret, &challenge).map(|mut p| {
            p[0] ^= 1;
            p
        });
        assert!(matches!(
            server.verify(&secret, &wrong.unwrap()),
            Err(IpcError::ImpostorClient)
        ));
        // La preuve du serveur ne sert pas de preuve du client (étiquettes différentes).
        let mut reflected = [0_u8; 32];
        reflected.copy_from_slice(&challenge[32..]);
        assert!(server.verify(&secret, &reflected).is_err());
        // Autre protocole.
        let mut foreign = hello;
        foreign[0] = b'X';
        assert!(matches!(
            ServerChallenge::answer(&secret, &foreign),
            Err(IpcError::UnknownProtocol)
        ));
    }
}
