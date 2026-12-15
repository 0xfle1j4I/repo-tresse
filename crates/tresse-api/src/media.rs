//! Vidéos et musique : options de téléchargement et résultat d'analyse.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Qualité demandée (hauteur d'image, ou audio seul).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum MediaQuality {
    /// Meilleure qualité disponible.
    #[serde(rename = "best")]
    Best,
    /// 2160p (4K)
    #[serde(rename = "2160")]
    P2160,
    /// 1440p
    #[serde(rename = "1440")]
    P1440,
    /// 1080p
    #[serde(rename = "1080")]
    P1080,
    /// 720p
    #[serde(rename = "720")]
    P720,
    /// 480p
    #[serde(rename = "480")]
    P480,
    /// 360p
    #[serde(rename = "360")]
    P360,
    /// Audio seul, MP3 avec pochette.
    #[serde(rename = "mp3")]
    Mp3,
    /// Audio seul, M4A.
    #[serde(rename = "m4a")]
    M4a,
}

impl MediaQuality {
    /// Vrai pour les qualités audio seul (rangées dans Musique).
    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::Mp3 | Self::M4a)
    }
}

/// Lisible partout (MP4 H.264 + AAC) ou meilleure qualité (AV1/VP9 en MKV).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Compatibility {
    /// MP4 H.264 + AAC.
    Compatible,
    /// Meilleurs codecs disponibles, en MKV.
    BestQuality,
}

/// Sous-titres intégrés.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Subtitles {
    /// Aucun.
    None,
    /// Français et anglais, intégrés au fichier.
    EmbedFrEn,
}

/// Réglages d'un téléchargement vidéo ou musique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct MediaOptions {
    /// Qualité.
    pub quality: MediaQuality,
    /// Format.
    pub compatibility: Compatibility,
    /// Sous-titres.
    pub subtitles: Subtitles,
    /// Titre choisi (nom du fichier) ; sinon celui trouvé par l'analyse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Portée d'une analyse : la vidéo seule ou toute la playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AnalysisScope {
    /// La vidéo désignée seulement.
    Single,
    /// Toute la playlist (ou la chaîne).
    Playlist,
}

/// Une qualité proposée, avec sa taille estimée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct QualityChoice {
    /// Qualité.
    pub quality: MediaQuality,
    /// Libellé ("1080p, MP4").
    pub label: String,
    /// Taille estimée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_bytes: Option<u64>,
}

/// Qualités proposées pour chaque format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QualitiesByFormat {
    /// MP4 H.264 + AAC.
    pub compatible: Vec<QualityChoice>,
    /// Meilleurs codecs, en MKV.
    pub best_quality: Vec<QualityChoice>,
}

/// Une vidéo d'une playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct PlaylistEntry {
    /// Position dans la playlist (à partir de 1).
    pub index: u32,
    /// Titre.
    pub title: String,
    /// Adresse de la vidéo.
    pub url: String,
    /// Durée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u64>,
}

/// Une playlist et ses vidéos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInfo {
    /// Titre de la playlist.
    pub title: String,
    /// Vidéos, dans l'ordre.
    pub entries: Vec<PlaylistEntry>,
}

/// Résultat de l'analyse d'une page vidéo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct MediaInfo {
    /// Titre de la vidéo.
    pub title: String,
    /// Site (hôte).
    pub site: String,
    /// Durée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u64>,
    /// Qualités disponibles, de la meilleure à la plus légère (format par défaut des réglages).
    pub qualities: Vec<QualityChoice>,
    /// Qualités et tailles de chaque format, pour suivre le choix du format (ajout compatible du
    /// 2026-12-14 : en MP4 compatible, pas de hauteur au-delà de la plus grande en H.264).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualities_by_format: Option<QualitiesByFormat>,
    /// Playlist, si l'analyse portait sur une playlist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist: Option<PlaylistInfo>,
}
