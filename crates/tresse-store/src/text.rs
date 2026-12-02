//! Écriture en texte des énumérations du domaine, telle qu'enregistrée dans la base (mêmes noms que
//! le contrat quand il existe). Une valeur inconnue à la lecture donne `None` : la ligne est alors
//! ignorée et signalée, jamais acceptée au hasard.

use tresse_core::{
    Category, Compatibility, CookieBrowser, ErrorKind, MediaQuality, Subtitles, Theme,
};

/// Une énumération et ses noms enregistrés.
pub(crate) trait Stored: Sized + Copy + 'static {
    /// Toutes les valeurs et leur nom.
    const NAMES: &'static [(Self, &'static str)];

    /// Nom enregistré.
    fn name(self) -> &'static str
    where
        Self: PartialEq,
    {
        Self::NAMES
            .iter()
            .find(|(value, _)| *value == self)
            .map_or("", |(_, name)| name)
    }

    /// Valeur d'un nom, ou `None` s'il est inconnu.
    fn parse(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(value, _)| *value)
    }
}

impl Stored for Category {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Videos, "videos"),
        (Self::Music, "music"),
        (Self::Documents, "documents"),
        (Self::Archives, "archives"),
        (Self::Programs, "programs"),
        (Self::Images, "images"),
        (Self::Other, "other"),
    ];
}

impl Stored for ErrorKind {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Connection, "connection"),
        (Self::Timeout, "timeout"),
        (Self::Server, "server"),
        (Self::Busy, "busy"),
        (Self::Forbidden, "forbidden"),
        (Self::NotFound, "notFound"),
        (Self::Disk, "disk"),
        (Self::Content, "content"),
        (Self::Media, "media"),
        (Self::Cancelled, "cancelled"),
    ];
}

impl Stored for MediaQuality {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Best, "best"),
        (Self::P2160, "2160"),
        (Self::P1440, "1440"),
        (Self::P1080, "1080"),
        (Self::P720, "720"),
        (Self::P480, "480"),
        (Self::P360, "360"),
        (Self::Mp3, "mp3"),
        (Self::M4a, "m4a"),
    ];
}

impl Stored for Compatibility {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Compatible, "compatible"),
        (Self::BestQuality, "bestQuality"),
    ];
}

impl Stored for Subtitles {
    const NAMES: &'static [(Self, &'static str)] =
        &[(Self::None, "none"), (Self::EmbedFrEn, "embedFrEn")];
}

impl Stored for CookieBrowser {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Firefox, "firefox"),
        (Self::Chrome, "chrome"),
        (Self::Edge, "edge"),
        (Self::Brave, "brave"),
        (Self::Opera, "opera"),
        (Self::Vivaldi, "vivaldi"),
    ];
}

impl Stored for Theme {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::System, "system"),
        (Self::Light, "light"),
        (Self::Dark, "dark"),
    ];
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use tresse_core::{
        Category, Compatibility, CookieBrowser, ErrorKind, MediaQuality, Subtitles, Theme,
    };

    use super::Stored;

    fn round_trips<T: Stored + PartialEq + std::fmt::Debug>() {
        let mut names = HashSet::new();
        for (value, name) in T::NAMES {
            assert!(names.insert(*name), "nom en double : {name}");
            assert_eq!(value.name(), *name);
            assert_eq!(T::parse(name), Some(*value));
        }
        assert_eq!(T::parse("inconnu"), None);
    }

    #[test]
    fn every_stored_name_is_unique_and_reads_back() {
        round_trips::<Category>();
        round_trips::<ErrorKind>();
        round_trips::<MediaQuality>();
        round_trips::<Compatibility>();
        round_trips::<Subtitles>();
        round_trips::<CookieBrowser>();
        round_trips::<Theme>();
        assert_eq!(Category::NAMES.len(), Category::ALL.len());
    }
}
