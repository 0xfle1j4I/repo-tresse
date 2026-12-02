//! Catégorie de rangement et nature d'un téléchargement.

use crate::FileName;

/// Catégorie de rangement : sous-dossier du dossier principal quand le rangement est activé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Vidéos.
    Videos,
    /// Musique.
    Music,
    /// Documents.
    Documents,
    /// Archives (images disque comprises).
    Archives,
    /// Programmes.
    Programs,
    /// Images.
    Images,
    /// Autres.
    Other,
}

impl Category {
    /// Toutes les catégories, dans l'ordre de l'interface.
    pub const ALL: [Self; 7] = [
        Self::Videos,
        Self::Music,
        Self::Documents,
        Self::Archives,
        Self::Programs,
        Self::Images,
        Self::Other,
    ];

    /// Catégorie d'une extension, sans tenir compte de la casse (MED-19, listes d'IDM-REA).
    pub fn from_extension(extension: &str) -> Self {
        let extension = extension.to_ascii_lowercase();
        let found = EXTENSIONS
            .iter()
            .find(|(_, list)| list.contains(&extension.as_str()));
        found.map_or(Self::Other, |(category, _)| *category)
    }

    /// Catégorie d'un nom de fichier, d'après son extension (`Other` sans extension connue).
    pub fn from_file_name(name: &FileName) -> Self {
        name.extension().map_or(Self::Other, Self::from_extension)
    }

    /// Catégorie d'une vidéo ou d'une musique (REL-17).
    pub const fn for_media(quality: MediaQuality) -> Self {
        if quality.is_audio_only() {
            Self::Music
        } else {
            Self::Videos
        }
    }

    /// Nom du sous-dossier, qui est aussi le libellé affiché.
    pub const fn folder_name(self) -> &'static str {
        match self {
            Self::Videos => "Vidéos",
            Self::Music => "Musique",
            Self::Documents => "Documents",
            Self::Archives => "Archives",
            Self::Programs => "Programmes",
            Self::Images => "Images",
            Self::Other => "Autres",
        }
    }
}

/// Extensions par catégorie (IDM-REA, `FileCategories.cs`) ; une image disque est une archive.
const EXTENSIONS: [(Category, &[&str]); 6] = [
    (
        Category::Videos,
        &[
            "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpg", "mpeg", "3gp", "ts",
            "m2ts",
        ],
    ),
    (
        Category::Music,
        &[
            "mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma", "alac", "aiff",
        ],
    ),
    (
        Category::Documents,
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "rtf",
            "epub", "csv", "md",
        ],
    ),
    (
        Category::Archives,
        &[
            "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "tgz", "iso", "cab", "zst",
        ],
    ),
    (
        Category::Programs,
        &[
            "exe",
            "msi",
            "msix",
            "msixbundle",
            "appx",
            "apk",
            "dmg",
            "deb",
            "rpm",
            "jar",
        ],
    ),
    (
        Category::Images,
        &[
            "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "tif", "tiff", "heic", "avif", "ico",
        ],
    ),
];

/// Nature d'un téléchargement.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DownloadKind {
    /// Fichier direct (HTTP, plusieurs connexions).
    File,
    /// Vidéo ou musique extraite d'une page (yt-dlp).
    Media(MediaOptions),
}

/// Réglages d'un téléchargement vidéo ou musique. Chaque champ est déjà valide par son type :
/// aucune règle ne lie les champs entre eux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaOptions {
    /// Qualité.
    pub quality: MediaQuality,
    /// Format.
    pub compatibility: Compatibility,
    /// Sous-titres.
    pub subtitles: Subtitles,
    /// Nom choisi, sans extension ; sinon le titre trouvé par l'analyse.
    pub title: Option<FileName>,
}

/// Qualité demandée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaQuality {
    /// Meilleure qualité disponible.
    Best,
    /// 2160p (4K).
    P2160,
    /// 1440p.
    P1440,
    /// 1080p.
    P1080,
    /// 720p.
    P720,
    /// 480p.
    P480,
    /// 360p.
    P360,
    /// Audio seul, MP3 avec pochette.
    Mp3,
    /// Audio seul, M4A.
    M4a,
}

impl MediaQuality {
    /// Vrai pour les qualités audio seul (rangées dans Musique).
    pub const fn is_audio_only(self) -> bool {
        matches!(self, Self::Mp3 | Self::M4a)
    }
}

/// Lisible partout (MP4 H.264 + AAC) ou meilleure qualité (codecs récents en MKV).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Compatibility {
    /// MP4 H.264 + AAC.
    Compatible,
    /// Meilleurs codecs disponibles, en MKV.
    BestQuality,
}

/// Sous-titres intégrés au fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Subtitles {
    /// Aucun.
    None,
    /// Français et anglais.
    EmbedFrEn,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Category, MediaQuality};
    use crate::FileName;

    #[test]
    fn med_19_classifies_files_by_extension() {
        let cases = [
            ("film.MP4", Category::Videos),
            ("clip.webm", Category::Videos),
            ("chanson.flac", Category::Music),
            ("rapport.pdf", Category::Documents),
            ("notes.md", Category::Documents),
            ("debian-13.iso", Category::Archives),
            ("archive.tar.gz", Category::Archives),
            ("setup.exe", Category::Programs),
            ("paquet.deb", Category::Programs),
            ("photo.JPEG", Category::Images),
            ("inconnu.xyz", Category::Other),
            ("sans-extension", Category::Other),
            (".bashrc", Category::Other),
        ];
        for (name, category) in cases {
            let name = FileName::new(name).unwrap();
            assert_eq!(Category::from_file_name(&name), category, "{name}");
        }
    }

    #[test]
    fn every_extension_belongs_to_one_category_only() {
        let mut seen = HashSet::new();
        for (_, list) in super::EXTENSIONS {
            for extension in list {
                assert!(seen.insert(*extension), "{extension} en double");
                assert_eq!(*extension, extension.to_ascii_lowercase());
            }
        }
    }

    #[test]
    fn rel_17_videos_and_music_get_their_own_folders() {
        assert_eq!(Category::for_media(MediaQuality::P1080), Category::Videos);
        assert_eq!(Category::for_media(MediaQuality::Best), Category::Videos);
        assert_eq!(Category::for_media(MediaQuality::Mp3), Category::Music);
        assert_eq!(Category::for_media(MediaQuality::M4a), Category::Music);
        assert_eq!(Category::Videos.folder_name(), "Vid\u{e9}os");
        assert_eq!(Category::Music.folder_name(), "Musique");
    }

    #[test]
    fn there_are_seven_distinct_categories() {
        let distinct: HashSet<Category> = Category::ALL.into_iter().collect();
        assert_eq!(distinct.len(), 7);
    }

    #[test]
    fn only_mp3_and_m4a_are_audio_only() {
        let audio: Vec<MediaQuality> = [
            MediaQuality::Best,
            MediaQuality::P2160,
            MediaQuality::P1440,
            MediaQuality::P1080,
            MediaQuality::P720,
            MediaQuality::P480,
            MediaQuality::P360,
            MediaQuality::Mp3,
            MediaQuality::M4a,
        ]
        .into_iter()
        .filter(|quality| quality.is_audio_only())
        .collect();
        assert_eq!(audio, [MediaQuality::Mp3, MediaQuality::M4a]);
    }
}
