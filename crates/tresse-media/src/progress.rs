//! Lecture des lignes balisées que yt-dlp écrit pendant un téléchargement (MED-01 à MED-04).
//!
//! Les arguments ([`crate::arguments`]) demandent à yt-dlp d'écrire des lignes qui commencent par
//! une balise : nom prévu, flux choisis, taille totale, progression de chaque flux, étapes de
//! traitement, fichier final. [`MediaProgress`] en tire une progression unique, même quand la vidéo
//! et l'audio sont téléchargés l'un après l'autre. Toute autre ligne est ignorée.
//!
//! Chemins et titre arrivent encodés en JSON (`%(title)j`) : un titre qui contient un retour à la
//! ligne reste sur une seule ligne et ne peut pas imiter une balise.
//!
//! Les lignes viennent d'un programme externe qui lit des pages web : elles sont bornées par le
//! lanceur, et rien ici ne panique ni ne grossit sans limite, quelle que soit l'entrée (fuzz
//! `ytdlp_progress`).

/// Balise du chemin prévu, écrit avant le téléchargement (texte JSON).
pub const NAME_MARKER: &str = "TRESSE_NAME";
/// Balise du titre de la vidéo (texte JSON).
pub const TITLE_MARKER: &str = "TRESSE_TITLE";
/// Balise des flux choisis (`137+140`).
pub const FORMATS_MARKER: &str = "TRESSE_FORMATS";
/// Balise de la taille totale annoncée (exacte ou estimée).
pub const SIZE_MARKER: &str = "TRESSE_SIZE";
/// Balise du fichier final, écrite après le dernier déplacement (texte JSON).
pub const FILE_MARKER: &str = "TRESSE_FILE";
/// Balise de la progression d'un flux.
pub const PROGRESS_MARKER: &str = "TRESSE_PROGRESS";
/// Balise d'une étape de traitement (fusion, conversion...).
pub const POSTPROCESS_MARKER: &str = "TRESSE_POST";

/// Nombre maximal de flux suivis (vidéo + audio en pratique ; au-delà, les flux sont ignorés).
const MAX_STREAMS: usize = 8;
/// Longueur maximale gardée d'un identifiant de flux ou d'un chemin annoncé.
const MAX_FIELD_CHARS: usize = 4096;

/// Étape en cours, à afficher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Téléchargement du flux vidéo (rang, nombre de flux).
    Video(usize, usize),
    /// Téléchargement d'un flux audio (rang, nombre de flux).
    Audio(usize, usize),
    /// Fusion de la vidéo et de l'audio.
    Merging,
    /// Conversion audio (MP3, M4A).
    ConvertingAudio,
    /// Ajout de la miniature.
    Thumbnail,
    /// Ajout des informations (titre, auteur...).
    Metadata,
    /// Ajout des sous-titres.
    Subtitles,
    /// Déplacement final.
    Finishing,
    /// Autre traitement de yt-dlp.
    Processing,
}

impl Phase {
    /// Texte en français, prêt à afficher.
    pub fn label(self) -> String {
        match self {
            Self::Video(rank, count) => format!("Téléchargement de la vidéo ({rank}/{count})"),
            Self::Audio(rank, count) => format!("Téléchargement de l'audio ({rank}/{count})"),
            Self::Merging => "Fusion de la vidéo et de l'audio...".to_owned(),
            Self::ConvertingAudio => "Conversion audio...".to_owned(),
            Self::Thumbnail => "Ajout de la miniature...".to_owned(),
            Self::Metadata => "Ajout des informations...".to_owned(),
            Self::Subtitles => "Ajout des sous-titres...".to_owned(),
            Self::Finishing => "Finalisation...".to_owned(),
            Self::Processing => "Traitement...".to_owned(),
        }
    }
}

/// Un flux suivi.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stream {
    format_id: String,
    downloaded: u64,
    total: Option<u64>,
}

/// Progression d'un téléchargement yt-dlp, mise à jour ligne par ligne.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaProgress {
    formats: Vec<String>,
    streams: Vec<Stream>,
    expected_total: Option<u64>,
    planned_path: Option<String>,
    title: Option<String>,
    final_path: Option<String>,
    phase: Option<Phase>,
    started: bool,
}

impl MediaProgress {
    /// Progression vide.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applique une ligne de sortie ; vrai si l'état a changé.
    pub fn apply(&mut self, line: &str) -> bool {
        let Some((marker, value)) = line.split_once(' ') else {
            return false;
        };
        let value = value.trim();
        match marker {
            NAME_MARKER => replace(&mut self.planned_path, json_text(value)),
            TITLE_MARKER => replace(&mut self.title, json_text(value)),
            FORMATS_MARKER => {
                self.formats = value
                    .split('+')
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .take(MAX_STREAMS)
                    .filter_map(bounded)
                    .collect();
                true
            }
            SIZE_MARKER => {
                self.expected_total = parse_bytes(value);
                true
            }
            FILE_MARKER => replace(&mut self.final_path, json_text(value)),
            PROGRESS_MARKER => self.apply_progress(value),
            POSTPROCESS_MARKER => self.apply_postprocess(value),
            _ => false,
        }
    }

    fn apply_progress(&mut self, value: &str) -> bool {
        let mut parts = value.split('|');
        let (Some(format_id), Some(status), Some(downloaded), Some(total), Some(estimate)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return false;
        };
        // Sous-titres et miniatures passent aussi par ici : seuls les flux choisis comptent.
        let rank = self.formats.iter().position(|id| id == format_id);
        if !self.formats.is_empty() && rank.is_none() {
            return false;
        }
        let total = parse_bytes(total).or_else(|| parse_bytes(estimate));
        let mut downloaded = parse_bytes(downloaded);
        if status == "finished" {
            // Un flux déjà présent sur le disque est annoncé terminé sans compteur d'octets.
            downloaded = total.or(downloaded);
        }
        if let Some(stream) = self.streams.iter_mut().find(|s| s.format_id == format_id) {
            stream.downloaded = downloaded.unwrap_or(stream.downloaded);
            stream.total = total;
        } else if self.streams.len() < MAX_STREAMS {
            let Some(format_id) = bounded(format_id) else {
                return false;
            };
            self.streams.push(Stream {
                format_id,
                downloaded: downloaded.unwrap_or(0),
                total,
            });
        } else {
            return false;
        }
        self.started = true;
        let count = self.formats.len();
        self.phase = match rank {
            Some(0) if count > 1 => Some(Phase::Video(1, count)),
            Some(index) if count > 1 => Some(Phase::Audio(index + 1, count)),
            _ => None,
        };
        true
    }

    fn apply_postprocess(&mut self, value: &str) -> bool {
        let mut parts = value.split('|');
        let (Some(name), Some("started")) = (parts.next(), parts.next()) else {
            return false;
        };
        self.phase = Some(match name {
            "Merger" => Phase::Merging,
            "ExtractAudio" => Phase::ConvertingAudio,
            "EmbedThumbnail" => Phase::Thumbnail,
            "Metadata" | "FFmpegMetadata" => Phase::Metadata,
            "EmbedSubtitle" => Phase::Subtitles,
            "MoveFiles" | "MoveFilesAfterDownload" => Phase::Finishing,
            _ => Phase::Processing,
        });
        true
    }

    /// Octets reçus, tous flux confondus.
    pub fn downloaded(&self) -> u64 {
        self.streams
            .iter()
            .fold(0_u64, |sum, stream| sum.saturating_add(stream.downloaded))
    }

    /// Taille totale : celle annoncée avant le téléchargement, sinon la somme des flux quand
    /// chacun connaît la sienne.
    pub fn total(&self) -> Option<u64> {
        if self.expected_total.is_some() {
            return self.expected_total;
        }
        if self.streams.is_empty() {
            return None;
        }
        self.streams.iter().try_fold(0_u64, |sum, stream| {
            stream.total.map(|total| sum.saturating_add(total))
        })
    }

    /// Le premier compteur d'octets est arrivé.
    pub fn started(&self) -> bool {
        self.started
    }

    /// Étape en cours (aucune pendant le téléchargement d'un flux unique).
    pub fn phase(&self) -> Option<Phase> {
        self.phase
    }

    /// Chemin prévu, annoncé avant le téléchargement (avant une éventuelle conversion audio).
    pub fn planned_path(&self) -> Option<&str> {
        self.planned_path.as_deref()
    }

    /// Titre de la vidéo, tel que yt-dlp le donne (texte extérieur, à nettoyer avant usage).
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// Fichier final, annoncé après le dernier déplacement.
    pub fn final_path(&self) -> Option<&str> {
        self.final_path.as_deref()
    }
}

/// Remplace un champ par une valeur lue ; une valeur illisible laisse l'état tel quel.
fn replace(field: &mut Option<String>, value: Option<String>) -> bool {
    match value {
        Some(value) => {
            *field = Some(value);
            true
        }
        None => false,
    }
}

/// Texte encodé en JSON (`"..."`), gardé s'il n'est ni vide ni démesuré.
fn json_text(value: &str) -> Option<String> {
    if value.len() > MAX_FIELD_CHARS * 6 {
        return None;
    }
    serde_json::from_str::<String>(value)
        .ok()
        .and_then(|text| bounded(&text))
}

/// Champ gardé s'il n'est ni vide ni démesuré.
fn bounded(value: &str) -> Option<String> {
    (!value.is_empty() && value.chars().count() <= MAX_FIELD_CHARS).then(|| value.to_owned())
}

/// Nombre d'octets écrit par yt-dlp : entier (`12345`) ou décimal (`1234.5`, partie entière
/// gardée) ; `NA`, négatif, notation scientifique ou valeur hors de `u64` donnent `None`.
pub(crate) fn parse_bytes(text: &str) -> Option<u64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    whole.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{MediaProgress, Phase, parse_bytes};

    fn progress(lines: &[&str]) -> MediaProgress {
        let mut progress = MediaProgress::new();
        for line in lines {
            progress.apply(line);
        }
        progress
    }

    #[test]
    fn med_01_combines_video_and_audio_streams_into_one_progress() {
        let mut progress = progress(&[
            r#"TRESSE_NAME "/home/a/Vid\u00e9os/tresse-8111111111111111.mp4""#,
            "TRESSE_FORMATS 137+140",
            "TRESSE_SIZE 1000",
        ]);

        assert!(progress.apply("TRESSE_PROGRESS 137|downloading|400|900|NA"));
        assert_eq!(progress.downloaded(), 400);
        assert_eq!(progress.total(), Some(1000));
        assert_eq!(progress.phase(), Some(Phase::Video(1, 2)));
        assert_eq!(
            progress.phase().map(Phase::label).as_deref(),
            Some("Téléchargement de la vidéo (1/2)")
        );

        progress.apply("TRESSE_PROGRESS 137|finished|900|900|NA");
        progress.apply("TRESSE_PROGRESS 140|downloading|50|100|NA");
        assert_eq!(progress.downloaded(), 950);
        assert_eq!(
            progress.phase().map(Phase::label).as_deref(),
            Some("Téléchargement de l'audio (2/2)")
        );

        progress.apply("TRESSE_POST Merger|started");
        assert_eq!(
            progress.phase().map(Phase::label).as_deref(),
            Some("Fusion de la vidéo et de l'audio...")
        );

        progress.apply(r#"TRESSE_FILE "/home/a/Vid\u00e9os/tresse-8111111111111111.mp4""#);
        let path = "/home/a/Vidéos/tresse-8111111111111111.mp4";
        assert_eq!(progress.final_path(), Some(path));
        assert_eq!(progress.planned_path(), Some(path));
    }

    #[test]
    fn med_02_stream_already_on_disk_counts_as_fully_downloaded() {
        let progress = progress(&[
            "TRESSE_FORMATS 137+140",
            "TRESSE_PROGRESS 137|finished|NA|900|NA",
        ]);

        assert_eq!(progress.downloaded(), 900);
        assert!(progress.started());
    }

    #[test]
    fn med_03_ignores_subtitles_and_unrelated_lines() {
        let mut progress = progress(&["TRESSE_FORMATS 18"]);

        assert!(!progress.apply("TRESSE_PROGRESS NA|downloading|10|20|NA"));
        assert!(!progress.apply("[youtube] Extracting URL: https://www.youtube.com/watch?v=x"));
        assert!(!progress.apply("WARNING: something"));
        assert!(!progress.apply("TRESSE_PROGRESS 18|downloading|10"));
        assert!(!progress.apply("TRESSE_POST Merger|finished"));
        assert!(!progress.apply("TRESSE_NAME"));
        assert_eq!(progress.downloaded(), 0);
        assert!(!progress.started());
    }

    #[test]
    fn med_04_uses_estimate_when_exact_size_is_unknown() {
        let progress = progress(&[
            "TRESSE_SIZE NA",
            "TRESSE_PROGRESS hls-720|downloading|300|NA|1234.5",
        ]);

        assert_eq!(progress.total(), Some(1234));
        assert_eq!(progress.phase(), None);
    }

    #[test]
    fn a_title_cannot_forge_a_marker_line() {
        let mut progress = MediaProgress::new();
        assert!(progress.apply(r#"TRESSE_TITLE "Clip\nTRESSE_FILE \"/etc/passwd\"""#));
        assert_eq!(progress.title(), Some("Clip\nTRESSE_FILE \"/etc/passwd\""));
        assert_eq!(progress.final_path(), None);
        // Texte non JSON, ou JSON qui n'est pas une chaîne : ligne ignorée.
        assert!(!progress.apply("TRESSE_FILE /etc/passwd"));
        assert!(!progress.apply("TRESSE_FILE 42"));
        assert!(!progress.apply(r#"TRESSE_NAME """#));
        assert_eq!(progress.final_path(), None);
        assert_eq!(progress.planned_path(), None);
    }

    #[test]
    fn total_is_unknown_until_every_stream_knows_its_size() {
        let mut progress = progress(&[
            "TRESSE_FORMATS 137+140",
            "TRESSE_PROGRESS 137|downloading|10|900|NA",
        ]);
        assert_eq!(progress.total(), Some(900));
        progress.apply("TRESSE_PROGRESS 140|downloading|10|NA|NA");
        assert_eq!(progress.total(), None);
    }

    #[test]
    fn a_progress_line_without_counter_keeps_the_previous_count() {
        let progress = progress(&[
            "TRESSE_FORMATS 18",
            "TRESSE_PROGRESS 18|downloading|500|1000|NA",
            "TRESSE_PROGRESS 18|downloading|NA|1000|NA",
        ]);
        assert_eq!(progress.downloaded(), 500);
    }

    #[test]
    fn the_number_of_streams_is_bounded() {
        let mut progress = MediaProgress::new();
        for id in 0..100 {
            progress.apply(&format!("TRESSE_PROGRESS f{id}|downloading|1|NA|NA"));
        }
        assert_eq!(progress.downloaded(), 8);
    }

    #[test]
    fn postprocessor_names_of_yt_dlp_become_phases() {
        for (name, phase) in [
            ("ExtractAudio", Phase::ConvertingAudio),
            ("EmbedThumbnail", Phase::Thumbnail),
            ("Metadata", Phase::Metadata),
            ("EmbedSubtitle", Phase::Subtitles),
            ("MoveFilesAfterDownload", Phase::Finishing),
            ("FixupM3u8", Phase::Processing),
        ] {
            let progress = progress(&[&format!("TRESSE_POST {name}|started")]);
            assert_eq!(progress.phase(), Some(phase), "{name}");
        }
    }

    #[test]
    fn byte_counts_accept_integers_and_decimals_only() {
        assert_eq!(parse_bytes("12345"), Some(12345));
        assert_eq!(parse_bytes("1234.5"), Some(1234));
        assert_eq!(parse_bytes("18446744073709551615"), Some(u64::MAX));
        for bad in [
            "NA",
            "",
            ".5",
            "-1",
            "1e10",
            "inf",
            "NaN",
            "1.2.3",
            "18446744073709551616",
            " 1",
        ] {
            assert_eq!(parse_bytes(bad), None, "{bad:?}");
        }
    }
}
