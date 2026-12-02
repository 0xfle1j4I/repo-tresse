//! Protocole navigateur et canal local.
//!
//! Trames de messagerie native (longueur + JSON), messages de l'extension validés et bornés, canal
//! local réservé à l'utilisateur (socket Unix ou tube nommé Windows) avec poignée de main HMAC
//! mutuelle, client bloquant pour l'hôte natif et la seconde instance. Aucune dépendance à Tokio :
//! l'hôte natif reste un programme à un fil ; le serveur asynchrone est dans `tresse-service`.
//!
//! Invariants : toute entrée est bornée (requête <= 1 Mio, liste de liens <= 8 Mio et 5 000 liens,
//! réponse <= 1 Mio) ; aucun message n'est envoyé avant que le serveur ait prouvé connaître le secret.
//!
//! Référence : ADR-0006.

mod channel;
mod error;
mod frame;
mod handshake;
mod message;
mod secret;

pub use channel::{
    APP_IDENTIFIER, Connection, DATA_DIR_VARIABLE, Endpoint, PORTABLE_MARKER, connect, data_dir,
    explicit_data_dir, secret_path,
};
pub use error::IpcError;
pub use frame::{
    MAX_LINKS_REQUEST, MAX_REPLY, MAX_REQUEST, encode_frame, frame_len, read_frame, write_frame,
};
pub use handshake::{CHALLENGE_LEN, ClientHello, HELLO_LEN, PROOF_LEN, ServerChallenge};
pub use message::{
    ActivateRequest, BrowserReply, BrowserRequest, DownloadRequest, Link, LinksRequest, MAX_LINKS,
    MAX_URL, MediaRequest, PrepareRequest, RequestHeaders,
};
pub use secret::{SECRET_LEN, Secret};

/// Exporte les types du protocole en TypeScript pour l'extension (`cargo xtask types`).
#[cfg(feature = "typescript")]
pub fn export_typescript(out_dir: &std::path::Path) -> Result<(), ts_rs::ExportError> {
    use ts_rs::TS;
    let cfg = ts_rs::Config::new()
        .with_large_int("number")
        .with_out_dir(out_dir);
    BrowserRequest::export_all(&cfg)?;
    BrowserReply::export_all(&cfg)?;
    Ok(())
}

/// Nom de l'hôte de messagerie native, tel que l'extension l'appelle.
pub const HOST_NAME: &str = "app.tresse.hote";
/// Identifiant de l'extension de Tresse, fixé par la clé publique de son manifeste (ADR-0010) :
/// la seule autorisée à parler à l'hôte.
pub const EXTENSION_ID: &str = "aaimkiidhabefibammcagilkccnncpbb";
/// Identifiant de l'extension pour Firefox et `LibreWolf` (`browser_specific_settings.gecko.id`).
pub const GECKO_EXTENSION_ID: &str = "tresse@app.tresse";
