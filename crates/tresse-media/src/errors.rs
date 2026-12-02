//! Erreurs de yt-dlp : traduites en français (MED-16, MED-17) et classées comme les erreurs HTTP
//! (ERR-05), pour que la politique de reprise s'applique aussi aux vidéos (REL-12).
//!
//! L'entrée est la dernière ligne `ERROR:` écrite par yt-dlp : un texte extérieur (il cite des
//! messages de sites web), nettoyé et borné avant d'être gardé.

use tresse_core::ErrorKind;

use crate::text::clean_text;

/// Longueur maximale gardée d'un message de yt-dlp, en caractères.
pub const MAX_MESSAGE_CHARS: usize = 300;

/// Message quand yt-dlp s'arrête en erreur sans rien expliquer.
pub const SILENT: &str = "yt-dlp s'est arrêté sans donner d'explication.";

/// Messages connus (motif cherché sans tenir compte de la casse, traduction), dans l'ordre de
/// priorité.
const KNOWN: &[(&str, &str)] = &[
    (
        "confirm your age",
        "Vidéo soumise à une limite d'âge : connectez-vous au site dans votre navigateur, puis \
         choisissez ce navigateur dans Réglages > Vidéos > Cookies du navigateur.",
    ),
    (
        "not a bot",
        "Le site demande de confirmer que vous n'êtes pas un robot : choisissez dans Réglages > \
         Vidéos > Cookies du navigateur celui où vous êtes connecté.",
    ),
    (
        "Sign in",
        "Le site demande une connexion : choisissez dans Réglages > Vidéos > Cookies du \
         navigateur celui où vous êtes connecté.",
    ),
    (
        "DRM",
        "Ce contenu est protégé par DRM : il ne peut pas être téléchargé.",
    ),
    ("Private video", "Cette vidéo est privée."),
    (
        "Video unavailable",
        "Vidéo indisponible (supprimée, privée ou bloquée dans votre pays).",
    ),
    (
        "Unsupported URL",
        "Aucune vidéo ni musique reconnue à cette adresse.",
    ),
    (
        "Requested format is not available",
        "Cette qualité n'est pas disponible pour cette vidéo.",
    ),
    (
        "is live",
        "C'est une diffusion en direct : attendez la fin du direct pour la télécharger.",
    ),
    (
        "cookies database",
        "Impossible de lire les cookies du navigateur choisi dans les réglages.",
    ),
    (
        "Failed to decrypt",
        "Impossible de lire les cookies du navigateur choisi : fermez-le ou choisissez Firefox.",
    ),
    ("HTTP Error 404", "Page introuvable (erreur 404)."),
    (
        "HTTP Error 403",
        "Accès refusé par le site (erreur 403) : une version plus récente des composants vidéo \
         règle souvent le problème.",
    ),
    (
        "getaddrinfo failed",
        "Pas de connexion Internet, ou adresse de site inconnue.",
    ),
    (
        "Name or service not known",
        "Pas de connexion Internet, ou adresse de site inconnue.",
    ),
];

/// Nature de l'erreur, lue dans le message brut (anglais) de yt-dlp ; les codes HTTP passent avant
/// le reste.
const KINDS: &[(&str, ErrorKind)] = &[
    ("HTTP Error 401", ErrorKind::Forbidden),
    ("HTTP Error 403", ErrorKind::Forbidden),
    ("HTTP Error 404", ErrorKind::NotFound),
    ("HTTP Error 410", ErrorKind::NotFound),
    ("HTTP Error 429", ErrorKind::Busy),
    ("HTTP Error 503", ErrorKind::Busy),
    ("HTTP Error 5", ErrorKind::Server),
    ("timed out", ErrorKind::Timeout),
    ("WinError 10060", ErrorKind::Timeout),
    ("getaddrinfo failed", ErrorKind::Connection),
    ("Name or service not known", ErrorKind::Connection),
    (
        "Temporary failure in name resolution",
        ErrorKind::Connection,
    ),
    ("urlopen error", ErrorKind::Connection),
    ("Connection reset", ErrorKind::Connection),
    ("Connection refused", ErrorKind::Connection),
    ("Connection aborted", ErrorKind::Connection),
    ("Remote end closed", ErrorKind::Connection),
    ("RemoteDisconnected", ErrorKind::Connection),
    ("IncompleteRead", ErrorKind::Connection),
    ("Did not get any data blocks", ErrorKind::Connection),
    ("Giving up after", ErrorKind::Connection),
    ("WinError 100", ErrorKind::Connection),
    ("No space left", ErrorKind::Disk),
    ("Errno 28", ErrorKind::Disk),
    ("Permission denied", ErrorKind::Disk),
];

/// Explication d'une erreur de yt-dlp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Explanation {
    /// Cas connu : message de Tresse, en français.
    Known(&'static str),
    /// Cas inconnu : message de yt-dlp, sans le préfixe de l'extracteur, nettoyé et borné.
    Unknown(String),
}

impl Explanation {
    /// Texte à afficher.
    pub fn text(&self) -> &str {
        match self {
            Self::Known(text) => text,
            Self::Unknown(text) => text,
        }
    }
}

/// Transforme `ERROR: [youtube] abc: Video unavailable` en message lisible, en français si
/// possible.
pub fn translate(error_line: Option<&str>) -> Explanation {
    let message = error_line.map(strip).unwrap_or_default();
    if message.is_empty() {
        return Explanation::Known(SILENT);
    }
    let lower = message.to_lowercase();
    KNOWN
        .iter()
        .find(|(pattern, _)| lower.contains(&pattern.to_lowercase()))
        .map_or_else(
            || Explanation::Unknown(message.clone()),
            |(_, text)| Explanation::Known(text),
        )
}

/// Nature de l'erreur ; [`ErrorKind::Media`] (pas de nouvelle tentative) quand rien ne la précise.
pub fn classify(error_line: Option<&str>) -> ErrorKind {
    let Some(line) = error_line else {
        return ErrorKind::Media;
    };
    let lower = line.to_lowercase();
    KINDS
        .iter()
        .find(|(pattern, _)| lower.contains(&pattern.to_lowercase()))
        .map_or(ErrorKind::Media, |(_, kind)| *kind)
}

/// Retire `ERROR:` et le préfixe de l'extracteur (`[youtube] abc123: `), nettoie et borne.
fn strip(line: &str) -> String {
    let line = line.trim();
    let message = line.strip_prefix("ERROR:").unwrap_or(line).trim_start();
    let message = message
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .map_or(message, |(_, rest)| without_video_id(rest.trim_start()));
    clean_text(message, MAX_MESSAGE_CHARS)
}

/// Retire un identifiant de vidéo en tête (`abc123: `) : un mot sans espace ni deux-points,
/// suivi de deux-points puis d'au moins un espacement.
fn without_video_id(text: &str) -> &str {
    let word_end = text
        .find(|c: char| c.is_whitespace() || c == ':')
        .unwrap_or(text.len());
    if word_end == 0 {
        return text;
    }
    match text.get(word_end..).and_then(|rest| rest.strip_prefix(':')) {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use tresse_core::ErrorKind;

    use super::{Explanation, SILENT, classify, translate};

    #[test]
    fn med_16_translates_common_errors() {
        for (line, expected) in [
            (
                "ERROR: [youtube] abc123: Video unavailable. This video has been removed",
                "Vidéo indisponible",
            ),
            (
                "ERROR: Unsupported URL: https://example.com/",
                "Aucune vidéo",
            ),
            (
                "ERROR: [youtube] abc: Sign in to confirm you\u{2019}re not a bot",
                "pas un robot",
            ),
            (
                "ERROR: [youtube] abc: Sign in to confirm your age",
                "limite d'âge",
            ),
            ("ERROR: [vimeo] 42: This video is DRM protected", "DRM"),
        ] {
            let explanation = translate(Some(line));
            assert!(
                matches!(explanation, Explanation::Known(text) if text.contains(expected)),
                "{line} -> {explanation:?}"
            );
        }
    }

    #[test]
    fn med_17_keeps_unknown_messages_without_extractor_prefix() {
        assert_eq!(
            translate(Some("ERROR: [generic] page: Something strange happened")),
            Explanation::Unknown("Something strange happened".to_owned())
        );
        assert_eq!(
            translate(Some("ERROR: [youtube] Something without id")).text(),
            "Something without id"
        );
        assert_eq!(
            translate(Some("ERROR: plain: message")).text(),
            "plain: message",
            "pas de préfixe d'extracteur : rien n'est retiré"
        );
    }

    #[test]
    fn missing_or_empty_errors_get_a_message() {
        assert_eq!(translate(None), Explanation::Known(SILENT));
        assert_eq!(translate(Some("ERROR:   ")), Explanation::Known(SILENT));
    }

    #[test]
    fn unknown_messages_are_cleaned_and_bounded() {
        let line = format!("ERROR: [x] y: bad\u{202e}\u{7} text {}", "z".repeat(1000));
        let text = translate(Some(&line)).text().to_owned();
        assert!(text.starts_with("bad text z"));
        assert_eq!(text.chars().count(), super::MAX_MESSAGE_CHARS);
    }

    #[test]
    fn err_05_classifies_yt_dlp_errors() {
        for (line, kind) in [
            (
                "ERROR: unable to download video data: HTTP Error 403: Forbidden",
                ErrorKind::Forbidden,
            ),
            (
                "ERROR: [generic] x: HTTP Error 404: Not Found",
                ErrorKind::NotFound,
            ),
            ("ERROR: HTTP Error 429: Too Many Requests", ErrorKind::Busy),
            ("ERROR: HTTP Error 502: Bad Gateway", ErrorKind::Server),
            ("ERROR: The read operation timed out", ErrorKind::Timeout),
            (
                "ERROR: <urlopen error [Errno -3] Temporary failure in name resolution>",
                ErrorKind::Connection,
            ),
            ("ERROR: Connection reset by peer", ErrorKind::Connection),
            ("ERROR: Giving up after 20 retries", ErrorKind::Connection),
            ("ERROR: [Errno 28] No space left on device", ErrorKind::Disk),
            ("ERROR: [youtube] abc: Video unavailable", ErrorKind::Media),
        ] {
            assert_eq!(classify(Some(line)), kind, "{line}");
        }
        assert_eq!(classify(None), ErrorKind::Media);
        assert!(classify(Some("ERROR: HTTP Error 503")).is_transient());
        assert!(!classify(Some("ERROR: Private video")).is_transient());
    }
}
