//! Erreurs du protocole et du canal local ; aucune ne contient de secret ni de contenu de message.

/// Erreur du protocole navigateur ou du canal local.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// La trame s'arrête avant la longueur annoncée (BRW-04).
    #[error("message tronqué")]
    Truncated,
    /// Trame plus grosse que permis (NEW-08).
    #[error("message trop gros : {len} octets, {max} au plus")]
    TooLarge {
        /// Longueur annoncée.
        len: usize,
        /// Maximum permis.
        max: usize,
    },
    /// JSON invalide, type inconnu ou champ inconnu (BRW-06).
    #[error("message illisible")]
    Malformed,
    /// Adresse autre que http ou https (BRW-06).
    #[error("adresse refusée : http ou https seulement")]
    UnsafeUrl,
    /// Champ texte trop long.
    #[error("champ trop long : {0}")]
    FieldTooLong(&'static str),
    /// Liste de liens trop longue.
    #[error("trop de liens : {0}, 5 000 au plus")]
    TooManyLinks(usize),
    /// Le serveur ne connaît pas le secret : rien ne lui est envoyé (NEW-10).
    #[error("le serveur n'a pas prouvé connaître le secret local")]
    ImpostorServer,
    /// Le client ne connaît pas le secret.
    #[error("le client n'a pas prouvé connaître le secret local")]
    ImpostorClient,
    /// Poignée de main d'un autre protocole ou d'une autre version.
    #[error("protocole inconnu")]
    UnknownProtocol,
    /// Fichier du secret local absent ou invalide.
    #[error("secret local illisible")]
    Secret,
    /// Aucun dossier de données utilisable (variables d'environnement absentes).
    #[error("dossier de données introuvable")]
    NoDataDir,
    /// Application injoignable dans le délai.
    #[error("application injoignable")]
    Unreachable,
    /// Entrée-sortie.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
