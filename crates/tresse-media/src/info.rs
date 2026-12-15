//! Résultat d'une analyse `yt-dlp -J --flat-playlist` (MED-13 à MED-15, T5.5).
//!
//! Le JSON vient d'un programme qui lit des pages web : chaque champ est lu avec son type attendu
//! (un champ d'un autre type est ignoré, comme un champ absent), les textes sont nettoyés et bornés,
//! les listes aussi. Aucune adresse relative ni d'un autre schéma que http(s) n'est gardée.

use std::cmp::Ordering;

use serde_json::{Map, Value};
use tresse_core::{Compatibility, HttpUrl, MediaQuality};

use crate::MediaError;
use crate::arguments::max_height;
use crate::text::clean_text;

/// Taille maximale de la réponse JSON lue (une playlist de 5 000 vidéos en fait quelques Mio).
pub const MAX_JSON_BYTES: usize = 64 * 1024 * 1024;
/// Formats gardés au plus (les grands sites en proposent une centaine).
const MAX_FORMATS: usize = 2_000;
/// Vidéos d'une playlist gardées au plus.
pub const MAX_ENTRIES: usize = 5_000;
/// Longueur maximale d'un titre gardé, en caractères.
const MAX_TITLE_CHARS: usize = 300;
/// Longueur maximale d'un identifiant, d'un codec ou d'un protocole, en caractères.
const MAX_CODE_CHARS: usize = 100;
/// Hauteurs proposées, de la plus grande à la plus petite.
const STANDARD_HEIGHTS: [(u32, MediaQuality); 6] = [
    (2160, MediaQuality::P2160),
    (1440, MediaQuality::P1440),
    (1080, MediaQuality::P1080),
    (720, MediaQuality::P720),
    (480, MediaQuality::P480),
    (360, MediaQuality::P360),
];
/// Titre donné à une vidéo qui n'en a pas.
pub const UNTITLED: &str = "Sans titre";

/// Un format proposé par le site.
#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    /// Identifiant (`137`, `hls-720`).
    pub id: String,
    /// Extension (`mp4`, `webm`).
    pub ext: String,
    /// Hauteur d'image.
    pub height: Option<u32>,
    /// Codec vidéo (`none` pour un flux audio seul).
    pub video_codec: Option<String>,
    /// Codec audio (`none` pour un flux vidéo seul).
    pub audio_codec: Option<String>,
    /// Taille annoncée (exacte ou approchée).
    pub size: Option<u64>,
    /// Débit total, en kbit/s.
    pub bitrate_kbps: Option<f64>,
    /// Protocole (`https`, `m3u8_native`...).
    pub protocol: Option<String>,
}

impl Format {
    fn has_video(&self) -> bool {
        self.video_codec.as_deref() != Some("none")
            && (self.video_codec.is_some() || self.height.is_some())
    }

    fn has_audio(&self) -> bool {
        self.audio_codec.as_deref() != Some("none")
    }

    /// Fichier servi d'un bloc, que yt-dlp préfère aux flux découpés (m3u8, dash).
    fn is_direct(&self) -> bool {
        matches!(self.protocol.as_deref(), None | Some("http" | "https"))
    }

    /// Préférence de codec de yt-dlp hors mode compatible : AV1, puis VP9, puis H.264.
    fn codec_rank(&self) -> u8 {
        match self.video_codec.as_deref() {
            Some(codec) if codec.starts_with("av01") => 3,
            Some(codec) if codec.starts_with("vp09") || codec.starts_with("vp9") => 2,
            Some(codec) if codec.starts_with("avc1") => 1,
            _ => 0,
        }
    }

    fn is_h264(&self) -> bool {
        self.video_codec
            .as_deref()
            .is_some_and(|codec| codec.starts_with("avc1"))
    }
}

/// Une vidéo d'une playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Adresse de la vidéo.
    pub url: HttpUrl,
    /// Titre.
    pub title: String,
    /// Durée, en secondes.
    pub duration_seconds: Option<f64>,
}

/// Une qualité proposée, avec sa taille estimée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// Qualité.
    pub quality: MediaQuality,
    /// Taille estimée (vidéo seule analysée).
    pub estimated_bytes: Option<u64>,
}

/// Résultat de l'analyse d'une adresse : une vidéo (avec ses formats) ou une playlist (avec ses
/// vidéos).
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Adresse de la page (celle de yt-dlp, sinon celle demandée).
    pub page_url: HttpUrl,
    /// Titre de la vidéo ou de la playlist.
    pub title: String,
    /// Auteur ou chaîne.
    pub uploader: Option<String>,
    /// Durée, en secondes.
    pub duration_seconds: Option<f64>,
    /// Playlist (ou chaîne).
    pub is_playlist: bool,
    /// Diffusion en direct.
    pub is_live: bool,
    /// Formats (vidéo seule).
    pub formats: Vec<Format>,
    /// Vidéos (playlist).
    pub entries: Vec<Entry>,
}

impl Analysis {
    /// Lit la réponse de `yt-dlp -J`.
    pub fn parse(json: &str, requested: &HttpUrl) -> Result<Self, MediaError> {
        if json.len() > MAX_JSON_BYTES {
            return Err(MediaError::OutputTooLarge);
        }
        let root: Value = serde_json::from_str(json).map_err(|_| MediaError::UnreadableOutput)?;
        let root = root.as_object().ok_or(MediaError::UnreadableOutput)?;
        let is_playlist = code(root, "_type").as_deref() == Some("playlist");
        let entries = if is_playlist {
            array(root, "entries")
                .iter()
                .filter_map(Value::as_object)
                .filter_map(entry)
                .take(MAX_ENTRIES)
                .collect()
        } else {
            Vec::new()
        };
        let formats = array(root, "formats")
            .iter()
            .filter_map(Value::as_object)
            .take(MAX_FORMATS)
            .map(format)
            .collect();
        let page_url = text(root, "webpage_url", HttpUrl::MAX_LEN)
            .and_then(|url| HttpUrl::parse(&url).ok())
            .unwrap_or_else(|| requested.clone());
        Ok(Self {
            page_url,
            title: title(root),
            uploader: text(root, "uploader", MAX_TITLE_CHARS)
                .or_else(|| text(root, "channel", MAX_TITLE_CHARS)),
            duration_seconds: seconds(root, "duration"),
            is_playlist,
            is_live: root.get("is_live").and_then(Value::as_bool) == Some(true),
            formats,
            entries,
        })
    }

    /// Hauteurs d'image disponibles, de la plus grande à la plus petite.
    pub fn available_heights(&self) -> Vec<u32> {
        let mut heights: Vec<u32> = self
            .formats
            .iter()
            .filter(|f| f.has_video())
            .filter_map(|f| f.height)
            .filter(|&h| h > 0)
            .collect();
        heights.sort_unstable_by(|a, b| b.cmp(a));
        heights.dedup();
        heights
    }

    /// Plus grande hauteur que yt-dlp donnera dans ce format : en mode compatible, il prend d'abord
    /// le H.264 (`-S vcodec:h264`), donc la plus grande hauteur en H.264 s'il y en a une.
    fn top_height(&self, compatibility: Compatibility) -> Option<u32> {
        let h264 = self
            .formats
            .iter()
            .filter(|f| f.has_video() && f.is_h264())
            .filter_map(|f| f.height)
            .max();
        match (compatibility, h264) {
            (Compatibility::Compatible, Some(height)) if height > 0 => Some(height),
            _ => self.available_heights().first().copied(),
        }
    }

    /// Qualités à proposer : meilleure, hauteurs standard jusqu'à la plus grande que ce format
    /// donnera, puis audio seul. Tailles estimées pour une vidéo seule ; toutes les hauteurs pour une
    /// playlist, dont les formats ne sont pas encore connus.
    pub fn offers(&self, compatibility: Compatibility) -> Vec<Offer> {
        let single = !self.is_playlist;
        let max = self.top_height(compatibility).filter(|_| single);
        let mut qualities = vec![MediaQuality::Best];
        qualities.extend(
            STANDARD_HEIGHTS
                .iter()
                .filter(|(height, _)| max.is_none_or(|max| *height <= max))
                .map(|(_, quality)| *quality),
        );
        qualities.extend([MediaQuality::Mp3, MediaQuality::M4a]);
        qualities
            .into_iter()
            .map(|quality| Offer {
                quality,
                estimated_bytes: single
                    .then(|| self.estimate_size(quality, compatibility))
                    .flatten(),
            })
            .collect()
    }

    /// Estime la taille pour une qualité, en imitant le choix des flux de yt-dlp (approximatif :
    /// sert à l'affichage).
    pub fn estimate_size(
        &self,
        quality: MediaQuality,
        compatibility: Compatibility,
    ) -> Option<u64> {
        let compatible = compatibility == Compatibility::Compatible;
        let audios: Vec<&Format> = self
            .formats
            .iter()
            .filter(|f| !f.has_video() && f.has_audio())
            .collect();
        match quality {
            // MP3 en qualité maximale : environ 256 kbit/s.
            MediaQuality::Mp3 => return self.duration_seconds.and_then(|s| bytes(s * 32_000.0)),
            MediaQuality::M4a => return self.size_of(best_audio(&audios, true)?),
            _ => {}
        }
        let limit = max_height(quality).unwrap_or(u32::MAX);
        let videos: Vec<&Format> = self
            .formats
            .iter()
            .filter(|f| f.has_video() && f.height.is_some())
            .collect();
        let allowed: Vec<&Format> = videos
            .iter()
            .copied()
            .filter(|f| f.height.is_some_and(|h| h <= limit))
            .collect();
        let mut pool = if allowed.is_empty() { videos } else { allowed };
        let video_only: Vec<&Format> = pool.iter().copied().filter(|f| !f.has_audio()).collect();
        if !video_only.is_empty() {
            pool = video_only;
        }
        if compatible {
            let h264: Vec<&Format> = pool.iter().copied().filter(|f| f.is_h264()).collect();
            if !h264.is_empty() {
                pool = h264;
            }
        }
        let video = first_best(&pool, |a, b| {
            a.height
                .cmp(&b.height)
                .then(a.is_direct().cmp(&b.is_direct()))
                .then(if compatible {
                    Ordering::Equal
                } else {
                    a.codec_rank().cmp(&b.codec_rank())
                })
                .then(bitrate(a).total_cmp(&bitrate(b)))
        })?;
        let video_size = self.size_of(video)?;
        if video.has_audio() {
            return Some(video_size);
        }
        match best_audio(&audios, compatible) {
            Some(audio) => video_size.checked_add(self.size_of(audio)?),
            None => Some(video_size),
        }
    }

    /// Taille annoncée, sinon débit (kbit/s) x durée.
    fn size_of(&self, format: &Format) -> Option<u64> {
        format.size.or_else(|| {
            let kbps = format.bitrate_kbps?;
            bytes(kbps * 125.0 * self.duration_seconds?)
        })
    }
}

fn bitrate(format: &Format) -> f64 {
    format.bitrate_kbps.unwrap_or(0.0)
}

fn best_audio<'a>(audios: &[&'a Format], prefer_m4a: bool) -> Option<&'a Format> {
    first_best(audios, |a, b| {
        a.is_direct()
            .cmp(&b.is_direct())
            .then((prefer_m4a && a.ext == "m4a").cmp(&(prefer_m4a && b.ext == "m4a")))
            .then(bitrate(a).total_cmp(&bitrate(b)))
    })
}

/// Le plus grand élément selon `compare` ; à égalité, le premier (comme un tri décroissant stable
/// suivi du premier élément).
fn first_best<'a>(
    items: &[&'a Format],
    compare: impl Fn(&Format, &Format) -> Ordering,
) -> Option<&'a Format> {
    let mut best: Option<&'a Format> = None;
    for &item in items {
        if best.is_none_or(|current| compare(item, current) == Ordering::Greater) {
            best = Some(item);
        }
    }
    best
}

/// Octets d'une estimation flottante, si elle est finie, positive et représentable.
fn bytes(value: f64) -> Option<u64> {
    // Exclut aussi NaN et les infinis.
    if !(0.0..1.8e19).contains(&value) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "valeur finie, positive et inférieure à u64::MAX vérifiée juste avant"
    )]
    Some(value as u64)
}

fn format(object: &Map<String, Value>) -> Format {
    Format {
        id: code(object, "format_id").unwrap_or_default(),
        ext: code(object, "ext").unwrap_or_default(),
        height: number(object, "height")
            .filter(|h| *h > 0.0 && *h <= 100_000.0)
            .and_then(bytes)
            .and_then(|h| u32::try_from(h).ok()),
        video_codec: code(object, "vcodec"),
        audio_codec: code(object, "acodec"),
        size: number(object, "filesize")
            .or_else(|| number(object, "filesize_approx"))
            .and_then(bytes),
        bitrate_kbps: number(object, "tbr").filter(|kbps| *kbps >= 0.0),
        protocol: code(object, "protocol"),
    }
}

fn entry(object: &Map<String, Value>) -> Option<Entry> {
    let url = text(object, "url", HttpUrl::MAX_LEN)
        .or_else(|| text(object, "webpage_url", HttpUrl::MAX_LEN))?;
    Some(Entry {
        url: HttpUrl::parse(&url).ok()?,
        title: title(object),
        duration_seconds: seconds(object, "duration"),
    })
}

fn title(object: &Map<String, Value>) -> String {
    text(object, "title", MAX_TITLE_CHARS).unwrap_or_else(|| UNTITLED.to_owned())
}

fn array<'a>(object: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    object
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Texte nettoyé (contrôles et caractères de direction retirés) et borné ; vide = absent.
fn text(object: &Map<String, Value>, key: &str, max_chars: usize) -> Option<String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(|value| clean_text(value, max_chars))
        .filter(|value| !value.is_empty())
}

fn code(object: &Map<String, Value>, key: &str) -> Option<String> {
    text(object, key, MAX_CODE_CHARS)
}

fn number(object: &Map<String, Value>, key: &str) -> Option<f64> {
    object
        .get(key)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
}

/// Durée plausible (moins de 1 000 jours).
fn seconds(object: &Map<String, Value>, key: &str) -> Option<f64> {
    number(object, key).filter(|s| (0.0..86_400_000.0).contains(s))
}

#[cfg(test)]
mod tests {
    use tresse_core::{Compatibility, HttpUrl, MediaQuality};

    use super::{Analysis, MAX_ENTRIES, Offer};
    use crate::{MediaError, arguments::max_height};

    const VIDEO_JSON: &str = r#"{
      "_type": "video", "title": "Mon clip", "uploader": "Artiste", "duration": 177,
      "webpage_url": "https://www.youtube.com/watch?v=abc",
      "formats": [
        { "format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 2872660, "tbr": 129 },
        { "format_id": "251", "ext": "webm", "vcodec": "none", "acodec": "opus", "filesize": 3211100, "tbr": 144 },
        { "format_id": "233", "ext": "mp4", "vcodec": "none", "protocol": "m3u8_native" },
        { "format_id": "270", "ext": "mp4", "height": 1080, "vcodec": "avc1.640028", "acodec": "none", "protocol": "m3u8_native", "tbr": 4693 },
        { "format_id": "137", "ext": "mp4", "height": 1080, "vcodec": "avc1.640028", "acodec": "none", "protocol": "https", "filesize": 74261552, "tbr": 3300 },
        { "format_id": "248", "ext": "webm", "height": 1080, "vcodec": "vp9", "acodec": "none", "protocol": "https", "filesize": 37563628, "tbr": 1694 },
        { "format_id": "399", "ext": "mp4", "height": 1080, "vcodec": "av01.0.08M.08", "acodec": "none", "filesize_approx": 40000000, "tbr": 1800 },
        { "format_id": "401", "ext": "mp4", "height": 2160, "vcodec": "av01.0.12M.08", "acodec": "none", "filesize": 197857558, "tbr": 9000 },
        { "format_id": "18", "ext": "mp4", "height": 360, "vcodec": "avc1.42001E", "acodec": "mp4a.40.2", "filesize": 9000000, "tbr": 400 }
      ]
    }"#;

    fn requested() -> HttpUrl {
        HttpUrl::parse("https://youtu.be/abc").unwrap()
    }

    #[test]
    fn med_13_reads_a_single_video_with_its_qualities() {
        let info = Analysis::parse(VIDEO_JSON, &requested()).unwrap();

        assert!(!info.is_playlist);
        assert_eq!(info.title, "Mon clip");
        assert_eq!(info.uploader.as_deref(), Some("Artiste"));
        assert_eq!(
            info.page_url.as_str(),
            "https://www.youtube.com/watch?v=abc"
        );
        assert_eq!(info.available_heights(), [2160, 1080, 360]);
        assert_eq!(info.formats.len(), 9);
    }

    #[test]
    fn med_14_estimates_sizes_like_yt_dlp_would_choose() {
        let info = Analysis::parse(VIDEO_JSON, &requested()).unwrap();
        let estimate = |quality, compatibility| info.estimate_size(quality, compatibility);

        // Compatible : H.264 1080p direct (pas le flux HLS sans taille) + AAC.
        assert_eq!(
            estimate(MediaQuality::P1080, Compatibility::Compatible),
            Some(74_261_552 + 2_872_660)
        );
        // 1080p sans contrainte : AV1 passe avant VP9 et H.264, comme dans yt-dlp.
        assert_eq!(
            estimate(MediaQuality::P1080, Compatibility::BestQuality),
            Some(40_000_000 + 3_211_100)
        );
        // Meilleure qualité : AV1 4K + Opus.
        assert_eq!(
            estimate(MediaQuality::Best, Compatibility::BestQuality),
            Some(197_857_558 + 3_211_100)
        );
        assert_eq!(
            estimate(MediaQuality::M4a, Compatibility::Compatible),
            Some(2_872_660)
        );
        assert_eq!(
            estimate(MediaQuality::Mp3, Compatibility::Compatible),
            Some(177 * 32_000)
        );
    }

    #[test]
    fn med_15_reads_playlist_entries() {
        let json = r#"{
          "_type": "playlist", "title": "Ma playlist",
          "entries": [
            { "_type": "url", "url": "https://www.youtube.com/watch?v=one", "title": "Un", "duration": 61 },
            { "_type": "url", "url": "two", "title": "Adresse relative ignorée" },
            { "_type": "url", "url": "file:///etc/passwd", "title": "Autre schéma ignoré" },
            { "_type": "url", "url": "https://www.youtube.com/watch?v=three", "title": "Trois" }
          ]
        }"#;

        let info = Analysis::parse(
            json,
            &HttpUrl::parse("https://www.youtube.com/playlist?list=x").unwrap(),
        )
        .unwrap();

        assert!(info.is_playlist);
        assert_eq!(info.title, "Ma playlist");
        let titles: Vec<&str> = info.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Un", "Trois"]);
        assert_eq!(info.entries[0].duration_seconds, Some(61.0));
        assert_eq!(
            info.page_url.as_str(),
            "https://www.youtube.com/playlist?list=x"
        );
    }

    #[test]
    fn offers_stop_at_the_highest_available_height() {
        let json = r#"{ "title": "Petit", "duration": 10, "formats": [
            { "format_id": "18", "ext": "mp4", "height": 720, "vcodec": "avc1", "acodec": "mp4a", "filesize": 1000 }
        ] }"#;
        let info = Analysis::parse(json, &requested()).unwrap();
        let offers = info.offers(Compatibility::Compatible);
        let qualities: Vec<MediaQuality> = offers.iter().map(|o| o.quality).collect();
        assert_eq!(
            qualities,
            [
                MediaQuality::Best,
                MediaQuality::P720,
                MediaQuality::P480,
                MediaQuality::P360,
                MediaQuality::Mp3,
                MediaQuality::M4a
            ]
        );
        assert_eq!(
            offers[0],
            Offer {
                quality: MediaQuality::Best,
                estimated_bytes: Some(1000)
            }
        );
    }

    #[test]
    fn compatible_offers_stop_at_the_highest_h264_height() {
        // 4K seulement en AV1 : en MP4 compatible, yt-dlp donnerait du 1080p (H.264).
        let info = Analysis::parse(VIDEO_JSON, &requested()).unwrap();
        let heights = |compatibility| -> Vec<MediaQuality> {
            info.offers(compatibility)
                .iter()
                .map(|o| o.quality)
                .filter(|q| max_height(*q).is_some())
                .collect()
        };
        assert_eq!(
            heights(Compatibility::Compatible),
            [
                MediaQuality::P1080,
                MediaQuality::P720,
                MediaQuality::P480,
                MediaQuality::P360
            ]
        );
        assert_eq!(
            heights(Compatibility::BestQuality),
            [
                MediaQuality::P2160,
                MediaQuality::P1440,
                MediaQuality::P1080,
                MediaQuality::P720,
                MediaQuality::P480,
                MediaQuality::P360
            ]
        );
    }

    #[test]
    fn without_h264_compatible_offers_keep_every_height() {
        let json = r#"{ "title": "VP9", "duration": 10, "formats": [
            { "format_id": "313", "ext": "webm", "height": 2160, "vcodec": "vp9", "acodec": "none", "filesize": 1000 }
        ] }"#;
        let info = Analysis::parse(json, &requested()).unwrap();
        assert_eq!(
            info.offers(Compatibility::Compatible)[1].quality,
            MediaQuality::P2160
        );
    }

    #[test]
    fn a_playlist_offers_every_height_without_estimate() {
        let json = r#"{ "_type": "playlist", "title": "P", "entries": [] }"#;
        let info = Analysis::parse(json, &requested()).unwrap();
        let offers = info.offers(Compatibility::Compatible);
        assert_eq!(offers.len(), 9);
        assert!(offers.iter().all(|o| o.estimated_bytes.is_none()));
    }

    #[test]
    fn unexpected_types_and_dirty_texts_are_tolerated() {
        let json = "{ \"title\": \"Titre\\u0007 \\u202Edanger\\nfin\", \"duration\": \"long\",
            \"uploader\": 42, \"is_live\": \"oui\", \"webpage_url\": \"javascript:alert(1)\",
            \"formats\": [ { \"format_id\": 7, \"height\": -3, \"filesize\": 1e300 }, \"x\" ] }";
        let info = Analysis::parse(json, &requested()).unwrap();
        assert_eq!(info.title, "Titre danger fin");
        assert_eq!(info.duration_seconds, None);
        assert_eq!(info.uploader, None);
        assert!(!info.is_live);
        assert_eq!(info.page_url, requested());
        assert_eq!(info.formats.len(), 1);
        assert_eq!(info.formats[0].height, None);
        assert_eq!(info.formats[0].size, None);
        assert_eq!(info.available_heights(), [] as [u32; 0]);
        assert_eq!(
            info.estimate_size(MediaQuality::Best, Compatibility::Compatible),
            None
        );
    }

    #[test]
    fn unreadable_or_huge_answers_are_refused() {
        for json in ["", "pas du json", "[1, 2]", "\"texte\""] {
            assert!(matches!(
                Analysis::parse(json, &requested()),
                Err(MediaError::UnreadableOutput)
            ));
        }
        let huge = " ".repeat(super::MAX_JSON_BYTES + 1);
        assert!(matches!(
            Analysis::parse(&huge, &requested()),
            Err(MediaError::OutputTooLarge)
        ));
    }

    #[test]
    fn long_playlists_are_bounded() {
        let entries: Vec<String> = (0..MAX_ENTRIES + 10)
            .map(|i| format!(r#"{{"url": "https://exemple.org/v/{i}", "title": "V{i}"}}"#))
            .collect();
        let json = format!(
            r#"{{"_type": "playlist", "entries": [{}]}}"#,
            entries.join(",")
        );
        let info = Analysis::parse(&json, &requested()).unwrap();
        assert_eq!(info.entries.len(), MAX_ENTRIES);
        assert_eq!(info.title, super::UNTITLED);
    }
}
