//! Liens copiés (UI-07) : un texte copié devient une proposition de téléchargement s'il ressemble à
//! un fichier ou à une page vidéo connue (règles d'IDM-REA, `MainViewModel.OnClipboardText`).
//!
//! Le texte copié n'est jamais journalisé ni gardé : seul le lien retenu part vers l'interface.

use tresse_api::{BackendEvent, Category, LinkKind};
use tresse_core::HttpUrl;

/// Longueur maximale d'un texte copié retenu (un lien plus long n'en est pas un qu'on tape).
pub const MAX_CLIPBOARD_CHARS: usize = 2048;

/// Lien copié à proposer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Proposal {
    /// Adresse, analysée.
    pub url: HttpUrl,
    /// Fichier ou page vidéo.
    pub kind: LinkKind,
    /// Nom tiré de l'adresse.
    pub file_name: Option<String>,
}

impl Proposal {
    /// Événement pour l'interface.
    pub(crate) fn event(self) -> BackendEvent {
        BackendEvent::ClipboardLink {
            url: self.url.as_str().to_owned(),
            kind: self.kind,
            file_name: self.file_name,
        }
    }
}

/// Proposition pour un texte copié : une adresse http(s) seule (sans espace, 2 048 caractères au
/// plus) qui désigne une page vidéo connue ou un fichier d'une catégorie connue.
pub(crate) fn proposal(text: &str) -> Option<Proposal> {
    let text = text.trim();
    if text.is_empty()
        || text.chars().count() > MAX_CLIPBOARD_CHARS
        || text.chars().any(char::is_whitespace)
    {
        return None;
    }
    let classified = crate::contract::classify(text).ok()?;
    if classified.kind == LinkKind::File && classified.category == Category::Other {
        return None;
    }
    Some(Proposal {
        url: HttpUrl::parse(text).ok()?,
        kind: classified.kind,
        file_name: classified.file_name,
    })
}

#[cfg(test)]
mod tests {
    use tresse_api::LinkKind;

    use super::{MAX_CLIPBOARD_CHARS, proposal};

    #[test]
    fn ui_07_copied_download_links_are_proposed() {
        let file = proposal("  https://exemple.org/pub/debian-13.iso \n").unwrap();
        assert_eq!(file.kind, LinkKind::File);
        assert_eq!(file.url.as_str(), "https://exemple.org/pub/debian-13.iso");
        assert_eq!(file.file_name.as_deref(), Some("debian-13.iso"));

        let video = proposal("https://www.youtube.com/watch?v=abc").unwrap();
        assert_eq!(video.kind, LinkKind::Media);
        let stream = proposal("https://cdn.exemple.org/live/master.m3u8?jeton=1").unwrap();
        assert_eq!(stream.kind, LinkKind::Media);
    }

    #[test]
    fn ui_07_other_texts_are_ignored() {
        for text in [
            "",
            "bonjour",
            "https://exemple.org/page",
            "https://exemple.org/",
            "ftp://exemple.org/a.zip",
            "javascript:alert(1)",
            "voir https://exemple.org/a.zip",
            "https://exemple.org/a.zip https://exemple.org/b.zip",
            "file:///etc/passwd",
        ] {
            assert_eq!(proposal(text), None, "{text:?}");
        }
        let long = format!(
            "https://exemple.org/{}.zip",
            "a".repeat(MAX_CLIPBOARD_CHARS)
        );
        assert_eq!(proposal(&long), None);
    }
}
