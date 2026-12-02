//! Erreurs du domaine : une seule énumération pour la crate (`docs/03-methodologie.md`, 6.2).

/// Valeur refusée par un constructeur du domaine.
///
/// Les textes restent internes (journaux, tests) : l'interface reçoit ses messages en français par
/// un seul module dédié, jamais `to_string()` d'une erreur. Aucune variante ne recopie la valeur
/// refusée, qui vient souvent de l'extérieur (taille, contenu sensible).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    /// Identifiant de téléchargement mal formé ou nul.
    #[error("identifiant de téléchargement invalide")]
    InvalidDownloadId,
    /// Adresse plus longue que la limite, reçue ou une fois normalisée.
    #[error("adresse trop longue ({len} octets, {max} au plus)")]
    UrlTooLong {
        /// Longueur constatée, en octets.
        len: usize,
        /// Limite, en octets.
        max: usize,
    },
    /// Adresse avec un caractère de contrôle, de direction ou d'espacement.
    #[error("adresse avec un caractère interdit (contrôle, direction ou espace)")]
    UrlForbiddenCharacter,
    /// Adresse illisible (relative, hôte vide ou invalide...).
    #[error("adresse illisible")]
    UrlUnparsable(#[source] url::ParseError),
    /// Ni http ni https.
    #[error("seules les adresses http et https sont prises en charge")]
    UrlUnsupportedScheme,
    /// Nom de fichier vide.
    #[error("nom de fichier vide")]
    FileNameEmpty,
    /// Nom de fichier trop long (caractères ou octets).
    #[error("nom de fichier trop long")]
    FileNameTooLong,
    /// Séparateur, caractère de contrôle ou de direction, ou caractère interdit sous Windows.
    #[error("nom de fichier avec un caractère interdit")]
    FileNameForbiddenCharacter,
    /// Espace ou point final, que Windows retirerait.
    #[error("nom de fichier terminé par une espace ou un point")]
    FileNameTrailingDotOrSpace,
    /// Nom de périphérique réservé par Windows (CON, NUL, COM1...).
    #[error("nom de fichier réservé par Windows")]
    FileNameReserved,
    /// Nom qui n'est pas en forme normale NFC.
    #[error("nom de fichier non normalisé (NFC)")]
    FileNameNotNfc,
    /// Dossier donné par un chemin relatif.
    #[error("dossier non absolu")]
    SaveDirNotAbsolute,
    /// Dossier dont le chemin contient `..`.
    #[error("dossier avec un composant parent (..)")]
    SaveDirHasParent,
    /// Dossier dont le chemin contient un octet nul.
    #[error("dossier avec un octet nul")]
    SaveDirNulByte,
    /// Chemin de dossier plus long que la limite.
    #[error("chemin de dossier trop long ({len} octets, {max} au plus)")]
    SaveDirTooLong {
        /// Longueur constatée, en octets.
        len: usize,
        /// Limite, en octets.
        max: usize,
    },
    /// Plage d'octets à l'envers, ou qui finit au dernier octet représentable.
    #[error("plage d'octets invalide")]
    InvalidByteRange,
    /// Progression au-delà de la fin d'un segment.
    #[error("progression au-delà de la fin du segment")]
    SegmentOverflow,
    /// Segments qui ne forment pas une partition exacte du fichier.
    #[error("les segments ne couvrent pas exactement le fichier")]
    PlanNotPartition,
    /// Plus de segments que la limite.
    #[error("trop de segments ({count}, {max} au plus)")]
    PlanTooManySegments {
        /// Nombre reçu.
        count: usize,
        /// Limite.
        max: usize,
    },
    /// Nombre de connexions hors des bornes.
    #[error("nombre de connexions hors de {min} à {max}")]
    ConnectionCountOutOfRange {
        /// Minimum accepté.
        min: u8,
        /// Maximum accepté.
        max: u8,
    },
    /// Message d'échec vide, trop long ou avec un caractère de contrôle.
    #[error("message d'échec invalide")]
    InvalidFailureMessage,
    /// Nombre maximal de tentatives hors des bornes.
    #[error("nombre de tentatives hors de 1 à {max}")]
    RetryAttemptsOutOfRange {
        /// Maximum accepté.
        max: u32,
    },
    /// Indice de segment inexistant.
    #[error("segment inexistant")]
    SegmentIndexOutOfRange,
    /// Segment trop petit pour être coupé en deux.
    #[error("segment trop petit pour être coupé")]
    SegmentTooSmallToSplit,
    /// Transition absente de la machine à états (bogue de l'appelant).
    #[error("transition refusée : {event} depuis {from}")]
    InvalidTransition {
        /// État de départ.
        from: &'static str,
        /// Événement refusé.
        event: &'static str,
    },
}
