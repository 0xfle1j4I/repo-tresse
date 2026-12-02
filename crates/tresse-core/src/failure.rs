//! Nature et description d'un échec.

use crate::CoreError;
use crate::text::{is_bidi_control, is_control};

/// Nature d'un échec, qui décide d'une nouvelle tentative ou non.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// Connexion impossible ou coupée.
    Connection,
    /// Le serveur ne répond plus.
    Timeout,
    /// Erreur du serveur (5xx).
    Server,
    /// Serveur saturé (429, 503).
    Busy,
    /// Accès refusé ou lien expiré (401, 403, page web à la place du fichier).
    Forbidden,
    /// Fichier introuvable (404, 410).
    NotFound,
    /// Disque plein ou écriture impossible.
    Disk,
    /// Contenu inattendu (taille ou plage incohérente, fichier changé sur le serveur).
    Content,
    /// Vidéo indisponible, protégée ou non reconnue (yt-dlp).
    Media,
    /// Arrêté par l'utilisateur.
    Cancelled,
}

impl ErrorKind {
    /// Classe un statut HTTP d'échec (ERR-01, mêmes règles qu'IDM-REA) : 401, 403, 451 = accès
    /// refusé ; 404, 410 = introuvable ; 408 = délai dépassé ; 429, 503, 509 = serveur saturé ;
    /// autres 5xx = erreur du serveur ; le reste = réponse inattendue.
    pub const fn from_http_status(status: u16) -> Self {
        match status {
            401 | 403 | 451 => Self::Forbidden,
            404 | 410 => Self::NotFound,
            408 => Self::Timeout,
            429 | 503 | 509 => Self::Busy,
            500..=599 => Self::Server,
            _ => Self::Content,
        }
    }

    /// Erreur passagère : la même requête a de bonnes chances de réussir un peu plus tard.
    pub const fn is_transient(self) -> bool {
        matches!(
            self,
            Self::Connection | Self::Timeout | Self::Server | Self::Busy
        )
    }
}

/// Ce que le moteur a constaté, avant classement (ERR-02). Le moteur traduit ses erreurs d'entrée-
/// sortie dans ces cas ; le domaine décide de leur nature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObservedError {
    /// Réponse HTTP d'échec, avec son statut.
    HttpStatus(u16),
    /// Nom d'hôte introuvable (DNS).
    HostNotFound,
    /// Connexion refusée, réinitialisée ou fermée en route.
    ConnectionLost,
    /// Négociation TLS impossible (certificat refusé compris).
    Tls,
    /// Plus aucune donnée reçue dans le délai.
    Stalled,
    /// Disque plein.
    DiskFull,
    /// Écriture refusée ou impossible (droits, dossier protégé, support retiré).
    DiskWrite,
    /// Erreur déjà expliquée par le moteur, avec sa nature.
    Explained(ErrorKind),
}

impl ObservedError {
    /// Nature de l'erreur : un disque plein n'est jamais pris pour une coupure réseau.
    pub const fn kind(self) -> ErrorKind {
        match self {
            Self::HttpStatus(status) => ErrorKind::from_http_status(status),
            Self::HostNotFound | Self::ConnectionLost | Self::Tls => ErrorKind::Connection,
            Self::Stalled => ErrorKind::Timeout,
            Self::DiskFull | Self::DiskWrite => ErrorKind::Disk,
            Self::Explained(kind) => kind,
        }
    }
}

/// Échec présenté à l'utilisateur.
///
/// Le message est écrit par Tresse, en français ; le détail du serveur, s'il y en a un, est un texte
/// venu de l'extérieur : nettoyé (contrôles et caractères de direction retirés, espaces resserrés) et
/// borné avant d'être gardé. Aucun détail interne (erreur système, trace) n'y figure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    kind: ErrorKind,
    message: String,
    server_detail: Option<String>,
}

impl Failure {
    /// Longueur maximale du message, en caractères.
    pub const MAX_MESSAGE_CHARS: usize = 300;
    /// Longueur maximale du détail du serveur, en caractères (`...` compris).
    pub const MAX_DETAIL_CHARS: usize = 1000;

    /// Échec avec son message ; refuse un message vide, trop long ou avec un caractère de contrôle
    /// ou de direction (ce serait un bogue de Tresse).
    pub fn new(kind: ErrorKind, message: &str) -> Result<Self, CoreError> {
        let valid = !message.trim().is_empty()
            && message.chars().count() <= Self::MAX_MESSAGE_CHARS
            && !message.chars().any(|c| is_control(c) || is_bidi_control(c));
        if !valid {
            return Err(CoreError::InvalidFailureMessage);
        }
        Ok(Self {
            kind,
            message: message.to_owned(),
            server_detail: None,
        })
    }

    /// Message générique, utilisé quand le message d'origine est inutilisable.
    pub const GENERIC_MESSAGE: &'static str = "Le téléchargement a échoué.";

    /// Échec avec le message générique (toujours valide).
    pub fn generic(kind: ErrorKind) -> Self {
        Self {
            kind,
            message: Self::GENERIC_MESSAGE.to_owned(),
            server_detail: None,
        }
    }

    /// Ajoute le texte renvoyé par le serveur, nettoyé et coupé (le reste est ignoré sans être lu
    /// en entier) ; un texte vide après nettoyage n'est pas gardé.
    #[must_use]
    pub fn with_server_detail(mut self, text: &str) -> Self {
        self.server_detail = clean_detail(text);
        self
    }

    /// Nature.
    pub const fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Message en français.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Texte du serveur, nettoyé.
    pub fn server_detail(&self) -> Option<&str> {
        self.server_detail.as_deref()
    }
}

/// Retire contrôles et caractères de direction, resserre les espaces ; au-delà de
/// `MAX_DETAIL_CHARS` caractères, garde le début suivi de `...`. Ne lit pas plus que nécessaire.
fn clean_detail(text: &str) -> Option<String> {
    let max = Failure::MAX_DETAIL_CHARS;
    let mut out: Vec<char> = Vec::new();
    let mut pending_space = false;
    let mut overflow = false;
    for c in text.chars() {
        if is_bidi_control(c) {
            continue;
        }
        if c.is_whitespace() || is_control(c) {
            pending_space = !out.is_empty();
            continue;
        }
        if out.len() + usize::from(pending_space) + 1 > max {
            overflow = true;
            break;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(c);
    }
    if overflow {
        out.truncate(max - 3);
        while out.last() == Some(&' ') {
            out.pop();
        }
        out.extend(['.', '.', '.']);
    }
    (!out.is_empty()).then(|| out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::{ErrorKind, Failure, ObservedError};
    use crate::CoreError;

    #[test]
    fn err_01_classifies_http_status() {
        let cases = [
            (401, ErrorKind::Forbidden),
            (403, ErrorKind::Forbidden),
            (451, ErrorKind::Forbidden),
            (404, ErrorKind::NotFound),
            (410, ErrorKind::NotFound),
            (408, ErrorKind::Timeout),
            (429, ErrorKind::Busy),
            (503, ErrorKind::Busy),
            (509, ErrorKind::Busy),
            (500, ErrorKind::Server),
            (502, ErrorKind::Server),
            (504, ErrorKind::Server),
            (599, ErrorKind::Server),
            (400, ErrorKind::Content),
            (416, ErrorKind::Content),
            (200, ErrorKind::Content),
            (600, ErrorKind::Content),
        ];
        for (status, kind) in cases {
            assert_eq!(ErrorKind::from_http_status(status), kind, "{status}");
        }
    }

    #[test]
    fn err_02_classifies_network_disk_and_explained_errors() {
        assert_eq!(ObservedError::HostNotFound.kind(), ErrorKind::Connection);
        assert_eq!(ObservedError::ConnectionLost.kind(), ErrorKind::Connection);
        assert_eq!(ObservedError::Tls.kind(), ErrorKind::Connection);
        assert_eq!(ObservedError::Stalled.kind(), ErrorKind::Timeout);
        // Un disque plein n'est jamais une coupure réseau : pas de nouvelle tentative automatique.
        assert_eq!(ObservedError::DiskFull.kind(), ErrorKind::Disk);
        assert!(!ObservedError::DiskFull.kind().is_transient());
        assert_eq!(ObservedError::DiskWrite.kind(), ErrorKind::Disk);
        assert_eq!(
            ObservedError::Explained(ErrorKind::Content).kind(),
            ErrorKind::Content
        );
        assert_eq!(ObservedError::HttpStatus(503).kind(), ErrorKind::Busy);
    }

    #[test]
    fn only_connection_timeout_server_and_busy_are_transient() {
        let transient: Vec<ErrorKind> = [
            ErrorKind::Connection,
            ErrorKind::Timeout,
            ErrorKind::Server,
            ErrorKind::Busy,
            ErrorKind::Forbidden,
            ErrorKind::NotFound,
            ErrorKind::Disk,
            ErrorKind::Content,
            ErrorKind::Media,
            ErrorKind::Cancelled,
        ]
        .into_iter()
        .filter(|kind| kind.is_transient())
        .collect();
        assert_eq!(
            transient,
            [
                ErrorKind::Connection,
                ErrorKind::Timeout,
                ErrorKind::Server,
                ErrorKind::Busy
            ]
        );
    }

    #[test]
    fn a_failure_needs_a_short_clean_message() {
        let failure =
            Failure::new(ErrorKind::NotFound, "Fichier introuvable sur le serveur.").unwrap();
        assert_eq!(failure.kind(), ErrorKind::NotFound);
        assert_eq!(failure.message(), "Fichier introuvable sur le serveur.");
        assert_eq!(failure.server_detail(), None);
        for message in [
            "",
            "   ",
            "deux\nlignes",
            "a\u{202e}b",
            &"x".repeat(Failure::MAX_MESSAGE_CHARS + 1),
        ] {
            assert_eq!(
                Failure::new(ErrorKind::Server, message),
                Err(CoreError::InvalidFailureMessage),
                "{message:?}"
            );
        }
        assert!(Failure::new(ErrorKind::Server, &"x".repeat(Failure::MAX_MESSAGE_CHARS)).is_ok());
    }

    #[test]
    fn the_generic_failure_is_valid() {
        let generic = Failure::generic(ErrorKind::Disk);
        assert_eq!(
            Failure::new(ErrorKind::Disk, generic.message()),
            Ok(generic)
        );
    }

    #[test]
    fn the_server_detail_is_cleaned_and_collapsed() {
        let failure = Failure::new(ErrorKind::Forbidden, "Lien expiré.")
            .unwrap()
            .with_server_detail("  403\u{0} Forbidden\r\n\t\u{202e}Acc\u{e8}s   refus\u{e9}  ");
        assert_eq!(
            failure.server_detail(),
            Some("403 Forbidden Acc\u{e8}s refus\u{e9}")
        );
        let empty = Failure::new(ErrorKind::Forbidden, "Lien expiré.")
            .unwrap()
            .with_server_detail(" \u{200e}\n\u{7f} ");
        assert_eq!(empty.server_detail(), None);
    }

    #[test]
    fn a_huge_server_page_is_cut_at_the_limit() {
        let page = "<html>".repeat(2_000_000);
        let failure = Failure::new(ErrorKind::Content, "Le serveur a renvoyé une page web.")
            .unwrap()
            .with_server_detail(&page);
        let detail = failure.server_detail().unwrap();
        assert_eq!(detail.chars().count(), Failure::MAX_DETAIL_CHARS);
        assert!(detail.ends_with("..."));
        assert!(detail.starts_with("<html><html>"));
    }

    #[test]
    fn a_detail_exactly_at_the_limit_is_not_cut() {
        let text = "y".repeat(Failure::MAX_DETAIL_CHARS);
        let failure = Failure::new(ErrorKind::Server, "Erreur du serveur.")
            .unwrap()
            .with_server_detail(&text);
        assert_eq!(failure.server_detail(), Some(text.as_str()));
    }

    #[test]
    fn one_character_past_the_limit_is_cut_even_after_a_space() {
        let max = Failure::MAX_DETAIL_CHARS;
        let expected = format!("{}...", "y".repeat(max - 3));
        for text in [
            "y".repeat(max + 1),
            // L'espace resserré compte : max - 1 lettres, une espace, une lettre = max + 1.
            format!("{} z", "y".repeat(max - 1)),
        ] {
            let failure = Failure::new(ErrorKind::Server, "Erreur du serveur.")
                .unwrap()
                .with_server_detail(&text);
            assert_eq!(failure.server_detail(), Some(expected.as_str()));
        }
    }
}
