//! Lignes de commande de yt-dlp (MED-05 à MED-09, T5.3).
//!
//! Règles de l'ADR-0007 :
//! - une liste d'arguments, jamais de shell ;
//! - `--ignore-config` en tête (aucun fichier de configuration lu, même à côté de l'exécutable) et
//!   `--no-plugin-dirs` (aucune extension de yt-dlp chargée) ;
//! - `--` juste avant l'adresse, qui ne peut donc jamais passer pour une option ;
//! - jamais `-U` ni `--exec` (test de régression ci-dessous) ;
//! - en-têtes limités à Referer et User-Agent, valeurs vérifiées ;
//! - cookies du navigateur seulement si l'utilisateur l'a choisi dans les réglages.
//!
//! Le titre de la vidéo n'entre jamais dans le modèle de nom de yt-dlp : ce modèle remplace les
//! variables d'environnement (`$HOME`) et les champs (`%(id)s`). yt-dlp écrit sous un nom technique
//! tiré de l'identifiant du téléchargement ([`work_stem`]) ; Tresse renomme le fichier fini avec
//! ses propres règles ([`final_name`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use tresse_core::{
    Compatibility, ConnectionCount, CookieBrowser, DownloadId, FileName, HttpUrl, MediaOptions,
    MediaQuality, SpeedLimit, Subtitles,
};
use tresse_engine::OriginNote;

use crate::MediaError;
use crate::progress::{
    FILE_MARKER, FORMATS_MARKER, NAME_MARKER, POSTPROCESS_MARKER, PROGRESS_MARKER, SIZE_MARKER,
    TITLE_MARKER,
};

/// Fragments parallèles au plus pour les flux découpés (HLS, DASH).
const MAX_FRAGMENTS: u8 = 8;
/// Titre gardé dans le nom du fichier, en octets UTF-8 (comme `%(title).150B` de yt-dlp) : le nom
/// et les suffixes de yt-dlp (`.f137.webm.part-Frag12`) tiennent dans les 255 octets de Linux.
pub const MAX_TITLE_BYTES: usize = 150;
/// Longueur maximale d'un User-Agent transmis.
const MAX_USER_AGENT_LEN: usize = 512;

/// Emplacement des outils.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPaths {
    /// Exécutable yt-dlp.
    pub yt_dlp: PathBuf,
    /// Exécutable Deno : certains sites l'exigent pour déchiffrer leurs flux ; sans lui, ils
    /// échouent.
    pub deno: Option<PathBuf>,
    /// Exécutable ffmpeg (fusion, conversion) ; sans lui, seuls les fichiers d'un bloc marchent.
    pub ffmpeg: Option<PathBuf>,
}

/// En-têtes de la page d'origine que certains lecteurs exigent. Les cookies de la page ne sont
/// jamais transmis : yt-dlp les appliquerait à tous les sites traversés.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageHeaders {
    referer: Option<HttpUrl>,
    user_agent: Option<String>,
}

impl PageHeaders {
    /// En-têtes vérifiés : un User-Agent vide, trop long ou avec un caractère hors ASCII visible
    /// est ignoré (jamais de retour à la ligne dans un en-tête).
    pub fn new(referer: Option<HttpUrl>, user_agent: Option<&str>) -> Self {
        let user_agent = user_agent
            .map(str::trim)
            .filter(|ua| {
                !ua.is_empty()
                    && ua.len() <= MAX_USER_AGENT_LEN
                    && ua.bytes().all(|b| (b' '..=b'~').contains(&b))
            })
            .map(str::to_owned);
        Self {
            referer,
            user_agent,
        }
    }

    fn arguments(&self) -> Vec<OsString> {
        let mut out = Vec::new();
        if let Some(referer) = &self.referer {
            out.push("--add-headers".into());
            out.push(format!("Referer:{}", referer.as_str()).into());
        }
        if let Some(user_agent) = &self.user_agent {
            out.push("--add-headers".into());
            out.push(format!("User-Agent:{user_agent}").into());
        }
        out
    }
}

/// Portée d'une analyse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// La vidéo désignée seulement.
    Single,
    /// Toute la playlist (ou la chaîne).
    Playlist,
}

/// Téléchargement d'une vidéo.
#[derive(Debug, Clone)]
pub struct DownloadSpec<'a> {
    /// Identifiant (nomme les fichiers de travail).
    pub id: DownloadId,
    /// Page de la vidéo.
    pub url: &'a HttpUrl,
    /// Dossier de destination.
    pub save_dir: &'a Path,
    /// Dossier des fichiers de travail de yt-dlp (ADR-0017) ; aucun : la destination.
    pub temp_dir: Option<&'a Path>,
    /// Qualité, format, sous-titres.
    pub options: &'a MediaOptions,
    /// Connexions par téléchargement (fragments parallèles, 8 au plus).
    pub connections: ConnectionCount,
    /// Limite de vitesse.
    pub speed_limit: SpeedLimit,
    /// En-têtes de la page.
    pub headers: &'a PageHeaders,
    /// Navigateur dont lire les cookies (choix explicite de l'utilisateur).
    pub cookies: Option<CookieBrowser>,
    /// Adresse d'origine notée sur le fichier terminé (NEW-07) ; sans effet sur les arguments.
    pub origin: OriginNote,
}

/// Arguments d'une analyse (`-J --flat-playlist` : une playlist est listée sans analyser chaque
/// vidéo, rapide même pour 500 vidéos).
pub fn analyze(
    tools: &ToolPaths,
    url: &HttpUrl,
    scope: Scope,
    headers: &PageHeaders,
    cookies: Option<CookieBrowser>,
) -> Vec<OsString> {
    let mut out = common(tools, cookies);
    out.extend(headers.arguments());
    out.extend(
        [
            "-J",
            "--flat-playlist",
            match scope {
                Scope::Single => "--no-playlist",
                Scope::Playlist => "--yes-playlist",
            },
        ]
        .map(OsString::from),
    );
    out.push("--".into());
    out.push(url.as_str().into());
    out
}

/// Arguments d'un téléchargement. Refuse un dossier que le modèle de nom de yt-dlp abîmerait.
pub fn download(tools: &ToolPaths, spec: &DownloadSpec<'_>) -> Result<Vec<OsString>, MediaError> {
    let template = output_template(spec.temp_dir.unwrap_or(spec.save_dir), &work_stem(spec.id))?;
    let mut out = common(tools, spec.cookies);
    let fragments = spec.connections.get().clamp(1, MAX_FRAGMENTS).to_string();
    // Lignes balisées lues par `MediaProgress`. Les textes (chemins, titre) passent en JSON
    // (`j`) : un titre avec un retour à la ligne ne peut pas imiter une balise.
    let prints = [
        format!("before_dl:{NAME_MARKER} %(filename)j"),
        format!("before_dl:{TITLE_MARKER} %(title)j"),
        format!("before_dl:{FORMATS_MARKER} %(format_id)s"),
        format!("before_dl:{SIZE_MARKER} %(filesize,filesize_approx)s"),
        format!("after_move:{FILE_MARKER} %(filepath)j"),
    ];
    out.extend(
        [
            "--no-playlist",
            "--newline",
            "--progress",
            "--no-simulate",
            "--no-mtime",
        ]
        .map(OsString::from),
    );
    for print in prints {
        out.push("--print".into());
        out.push(print.into());
    }
    out.push("--progress-template".into());
    out.push(
        format!(
            "download:{PROGRESS_MARKER} %(info.format_id)s|%(progress.status)s\
             |%(progress.downloaded_bytes)s|%(progress.total_bytes)s\
             |%(progress.total_bytes_estimate)s"
        )
        .into(),
    );
    out.push("--progress-template".into());
    out.push(
        format!("postprocess:{POSTPROCESS_MARKER} %(progress.postprocessor)s|%(progress.status)s")
            .into(),
    );
    out.push("-o".into());
    out.push(template.into());
    // Coupures réseau : yt-dlp insiste lui-même (de 1 à 30 s d'attente) avant que Tresse ne relance
    // le téléchargement entier, qui reprend alors là où il s'était arrêté (REL-12).
    out.extend(
        [
            "-N",
            &fragments,
            "--retries",
            "20",
            "--fragment-retries",
            "30",
            "--socket-timeout",
            "30",
            "--retry-sleep",
            "exp=1:30",
            "--retry-sleep",
            "fragment:exp=1:20",
        ]
        .map(OsString::from),
    );
    if let Some(limit) = spec.speed_limit.bytes_per_second() {
        out.push("-r".into());
        out.push(limit.to_string().into());
    }
    out.extend(spec.headers.arguments());
    out.extend(
        format(spec.options, tools.ffmpeg.is_some())
            .into_iter()
            .map(OsString::from),
    );
    out.push("--".into());
    out.push(spec.url.as_str().into());
    Ok(out)
}

/// Choix des flux, conversion et intégrations selon la qualité demandée.
///
/// Sans ffmpeg (Linux sans le paquet), aucun traitement n'est demandé : fusion, conversion et
/// intégrations échoueraient. yt-dlp prend alors le meilleur fichier d'un seul bloc, tel quel.
///
/// L'intégration de la miniature n'accepte que certains conteneurs (MP4, MKV, M4A, MP3...) : quand
/// yt-dlp garde un fichier unique dans un autre (webm, ogg), `--remux-video` le range d'abord dans
/// MP4 (mode compatible, si c'en est déjà un) ou dans MKV, qui accepte tous les codecs.
pub fn format(options: &MediaOptions, ffmpeg: bool) -> Vec<&'static str> {
    let compatible = options.compatibility == Compatibility::Compatible;
    let sort = sort_order(compatible, max_height(options.quality));
    if !ffmpeg {
        if options.quality.is_audio_only() {
            return vec!["-f", "ba[ext=m4a]/ba/b"];
        }
        let mut out = vec!["-f", "b"];
        if let Some(sort) = sort {
            out.extend(["-S", sort]);
        }
        return out;
    }
    match options.quality {
        MediaQuality::Mp3 => {
            return vec![
                "-f",
                "ba/b",
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
                "--embed-thumbnail",
                "--embed-metadata",
            ];
        }
        MediaQuality::M4a => {
            return vec![
                "-f",
                "ba[ext=m4a]/ba/b",
                "-x",
                "--audio-format",
                "m4a",
                "--embed-thumbnail",
                "--embed-metadata",
            ];
        }
        _ => {}
    }
    let mut out = vec!["-f", "bv*+ba/b"];
    // Ordre de préférence : en mode compatible, H.264 + AAC d'abord ; puis la plus haute
    // résolution sans dépasser la limite demandée.
    if let Some(sort) = sort {
        out.extend(["-S", sort]);
    }
    out.extend(if compatible {
        [
            "--merge-output-format",
            "mp4",
            "--remux-video",
            "mp4>mp4/mkv",
        ]
    } else {
        ["--merge-output-format", "mkv", "--remux-video", "mkv"]
    });
    out.extend(["--embed-metadata", "--embed-thumbnail"]);
    if options.subtitles == Subtitles::EmbedFrEn {
        out.extend(["--write-subs", "--sub-langs", "fr.*,en.*", "--embed-subs"]);
    }
    out
}

/// Hauteur maximale d'une qualité vidéo.
pub const fn max_height(quality: MediaQuality) -> Option<u32> {
    match quality {
        MediaQuality::P2160 => Some(2160),
        MediaQuality::P1440 => Some(1440),
        MediaQuality::P1080 => Some(1080),
        MediaQuality::P720 => Some(720),
        MediaQuality::P480 => Some(480),
        MediaQuality::P360 => Some(360),
        MediaQuality::Best | MediaQuality::Mp3 | MediaQuality::M4a => None,
    }
}

/// Valeur de `-S` (chaîne statique : aucune donnée extérieure n'y entre).
const fn sort_order(compatible: bool, height: Option<u32>) -> Option<&'static str> {
    Some(match (compatible, height) {
        (false, None) => return None,
        (true, None) => "vcodec:h264,acodec:m4a",
        (true, Some(2160)) => "vcodec:h264,res:2160,acodec:m4a",
        (true, Some(1440)) => "vcodec:h264,res:1440,acodec:m4a",
        (true, Some(1080)) => "vcodec:h264,res:1080,acodec:m4a",
        (true, Some(720)) => "vcodec:h264,res:720,acodec:m4a",
        (true, Some(480)) => "vcodec:h264,res:480,acodec:m4a",
        (true, Some(_)) => "vcodec:h264,res:360,acodec:m4a",
        (false, Some(2160)) => "res:2160",
        (false, Some(1440)) => "res:1440",
        (false, Some(1080)) => "res:1080",
        (false, Some(720)) => "res:720",
        (false, Some(480)) => "res:480",
        (false, Some(_)) => "res:360",
    })
}

/// Arguments communs : configuration et extensions ignorées, sortie sans couleur en UTF-8, outils
/// désignés par leur chemin absolu.
fn common(tools: &ToolPaths, cookies: Option<CookieBrowser>) -> Vec<OsString> {
    let mut out: Vec<OsString> = [
        "--ignore-config",
        "--no-plugin-dirs",
        "--color",
        "never",
        "--encoding",
        "utf-8",
    ]
    .map(OsString::from)
    .into();
    if let Some(deno) = &tools.deno {
        out.push("--js-runtimes".into());
        let mut runtime = OsString::from("deno:");
        runtime.push(deno);
        out.push(runtime);
    }
    if let Some(ffmpeg) = &tools.ffmpeg {
        out.push("--ffmpeg-location".into());
        out.push(ffmpeg.into());
    }
    if let Some(browser) = cookies {
        out.push("--cookies-from-browser".into());
        out.push(browser_name(browser).into());
    }
    out
}

const fn browser_name(browser: CookieBrowser) -> &'static str {
    match browser {
        CookieBrowser::Firefox => "firefox",
        CookieBrowser::Chrome => "chrome",
        CookieBrowser::Edge => "edge",
        CookieBrowser::Brave => "brave",
        CookieBrowser::Opera => "opera",
        CookieBrowser::Vivaldi => "vivaldi",
    }
}

/// Nom technique des fichiers de travail de yt-dlp : `tresse-<16 caractères de l'identifiant>`.
/// Stable d'une reprise à l'autre (yt-dlp retrouve ses `.part`) et propre au téléchargement : les
/// restes se reconnaissent sans risque de toucher un fichier de l'utilisateur.
pub fn work_stem(id: DownloadId) -> String {
    let simple = id.as_uuid().simple().to_string();
    format!("tresse-{}", simple.get(16..).unwrap_or(&simple))
}

/// Modèle de sortie : dossier (avec `%` doublé) + nom technique + extension choisie par yt-dlp.
///
/// yt-dlp remplace `$NOM` et `${NOM}` par des variables d'environnement dans tout le modèle, sans
/// échappement possible : un dossier qui contient `$` est refusé avec un message clair plutôt que
/// d'écrire ailleurs. Un chemin non UTF-8 est refusé aussi.
fn output_template(save_dir: &Path, stem: &str) -> Result<String, MediaError> {
    let dir = save_dir.to_str().ok_or(MediaError::UnsupportedDirectory)?;
    if dir.contains('$') {
        return Err(MediaError::UnsupportedDirectory);
    }
    let separator = std::path::MAIN_SEPARATOR;
    let dir = dir.trim_end_matches(['/', std::path::MAIN_SEPARATOR]);
    Ok(format!(
        "{}{separator}{stem}.%(ext)s",
        dir.replace('%', "%%")
    ))
}

/// Nom définitif : le titre choisi (ou celui de la vidéo), nettoyé et coupé à 150 octets, suivi de
/// l'extension produite par yt-dlp.
pub fn final_name(title: &str, extension: &str) -> FileName {
    let stem = FileName::sanitize(title);
    let mut kept = stem.as_str();
    while kept.len() > MAX_TITLE_BYTES {
        let cut = kept
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        kept = kept.get(..cut).unwrap_or_default();
    }
    let kept = kept.trim_end_matches([' ', '.']);
    let kept = if kept.is_empty() {
        FileName::FALLBACK
    } else {
        kept
    };
    let extension: String = extension
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(10)
        .collect();
    if extension.is_empty() {
        return FileName::sanitize(kept);
    }
    FileName::sanitize(&format!("{kept}.{extension}"))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use tresse_core::{
        Compatibility, ConnectionCount, CookieBrowser, DownloadId, FileName, HttpUrl, MediaOptions,
        MediaQuality, SpeedLimit, Subtitles,
    };

    use super::{
        DownloadSpec, OriginNote, PageHeaders, Scope, ToolPaths, analyze, download, final_name,
        format, work_stem,
    };
    use crate::MediaError;

    fn options(quality: MediaQuality, compatibility: Compatibility) -> MediaOptions {
        MediaOptions {
            quality,
            compatibility,
            subtitles: Subtitles::None,
            title: None,
        }
    }

    fn after<'a>(arguments: &'a [&str], option: &str) -> &'a str {
        let index = arguments.iter().position(|a| *a == option).unwrap();
        arguments[index + 1]
    }

    fn tools() -> ToolPaths {
        ToolPaths {
            yt_dlp: PathBuf::from("/opt/tresse/yt-dlp"),
            deno: Some(PathBuf::from("/opt/tresse/deno")),
            ffmpeg: Some(PathBuf::from("/usr/bin/ffmpeg")),
        }
    }

    fn id() -> DownloadId {
        DownloadId::parse("01234567-89ab-cdef-8111-111111111111").unwrap()
    }

    fn text(arguments: &[OsString]) -> Vec<String> {
        arguments
            .iter()
            .map(|a| a.to_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn med_05_compatible_1080p_prefers_h264_and_aac_in_mp4() {
        let arguments = format(
            &options(MediaQuality::P1080, Compatibility::Compatible),
            true,
        );

        assert_eq!(after(&arguments, "-f"), "bv*+ba/b");
        assert_eq!(after(&arguments, "-S"), "vcodec:h264,res:1080,acodec:m4a");
        assert_eq!(after(&arguments, "--merge-output-format"), "mp4");
        // Un fichier unique en WebM ou Ogg passe en MKV avant l'intégration de la miniature.
        assert_eq!(after(&arguments, "--remux-video"), "mp4>mp4/mkv");
        assert!(!arguments.contains(&"--embed-subs"));
    }

    #[test]
    fn med_06_best_quality_without_compatibility_keeps_yt_dlp_order_in_mkv() {
        let mut options = options(MediaQuality::Best, Compatibility::BestQuality);
        options.subtitles = Subtitles::EmbedFrEn;
        let arguments = format(&options, true);

        assert!(!arguments.contains(&"-S"));
        assert_eq!(after(&arguments, "--merge-output-format"), "mkv");
        assert_eq!(after(&arguments, "--remux-video"), "mkv");
        assert!(arguments.contains(&"--embed-subs"));
        assert_eq!(after(&arguments, "--sub-langs"), "fr.*,en.*");
    }

    #[test]
    fn med_07_mp3_extracts_audio_with_cover() {
        let arguments = format(&options(MediaQuality::Mp3, Compatibility::Compatible), true);

        assert_eq!(after(&arguments, "--audio-format"), "mp3");
        assert!(arguments.contains(&"-x"));
        assert!(arguments.contains(&"--embed-thumbnail"));
    }

    #[test]
    fn every_video_height_limits_the_resolution() {
        for (quality, height) in [
            (MediaQuality::P2160, "2160"),
            (MediaQuality::P1440, "1440"),
            (MediaQuality::P720, "720"),
            (MediaQuality::P480, "480"),
            (MediaQuality::P360, "360"),
        ] {
            let free = format(&options(quality, Compatibility::BestQuality), true);
            assert_eq!(after(&free, "-S"), format!("res:{height}"));
            let compatible = format(&options(quality, Compatibility::Compatible), true);
            assert_eq!(
                after(&compatible, "-S"),
                format!("vcodec:h264,res:{height},acodec:m4a")
            );
        }
        let m4a = format(&options(MediaQuality::M4a, Compatibility::Compatible), true);
        assert_eq!(after(&m4a, "-f"), "ba[ext=m4a]/ba/b");
    }

    #[test]
    fn without_ffmpeg_no_processing_is_requested() {
        for quality in [MediaQuality::Best, MediaQuality::P720, MediaQuality::Mp3] {
            for compatibility in [Compatibility::Compatible, Compatibility::BestQuality] {
                let mut options = options(quality, compatibility);
                options.subtitles = Subtitles::EmbedFrEn;
                let arguments = format(&options, false);
                for processing in [
                    "-x",
                    "--merge-output-format",
                    "--remux-video",
                    "--embed-thumbnail",
                    "--embed-metadata",
                    "--embed-subs",
                    "--write-subs",
                ] {
                    assert!(!arguments.contains(&processing), "{quality:?} {processing}");
                }
                assert_ne!(
                    after(&arguments, "-f"),
                    "bv*+ba/b",
                    "pas de fusion sans ffmpeg"
                );
            }
        }
    }

    #[test]
    fn med_08_file_is_named_after_the_chosen_title() {
        assert_eq!(
            final_name("MobLand S02E06 VF", "mp4").as_str(),
            "MobLand S02E06 VF.mp4"
        );
        // Plus de modèle de yt-dlp dans le nom : `%` et `$` restent tels quels.
        assert_eq!(
            final_name("Ce que 100% des gens ignorent : vidéo", "mkv").as_str(),
            "Ce que 100% des gens ignorent _ vidéo.mkv"
        );
        assert_eq!(
            final_name("Gagner $HOME/../x", "mp3").as_str(),
            "x.mp3",
            "seul le dernier composant d'un titre qui ressemble à un chemin est gardé"
        );
        assert_eq!(final_name("   ", "mp4").as_str(), "telechargement.mp4");
        assert_eq!(final_name("Clip", "m\u{301}p/4").as_str(), "Clip.mp4");
    }

    #[test]
    fn med_09_long_titles_are_shortened() {
        assert_eq!(
            final_name(&"a".repeat(300), "mp4").as_str(),
            format!("{}.mp4", "a".repeat(150))
        );
        // Coupé à 150 octets sur une limite de caractère, puis espaces finales retirées : 74 "é"
        // (148 octets) + espace + "é" (2 octets) dépasse, le "é" final saute, puis l'espace.
        let name = final_name(&format!("{} {}zz", "é".repeat(74), "é"), "webm");
        assert_eq!(name.as_str(), format!("{}.webm", "é".repeat(74)));
        assert!(FileName::new(name.as_str()).is_ok());
    }

    #[test]
    fn work_files_are_named_after_the_download() {
        assert_eq!(work_stem(id()), "tresse-8111111111111111");
    }

    #[test]
    fn analysis_ignores_configuration_and_ends_with_the_address() {
        let url = HttpUrl::parse("https://www.youtube.com/watch?v=abc&list=xyz").unwrap();
        let headers = PageHeaders::new(
            Some(HttpUrl::parse("https://www.youtube.com/").unwrap()),
            Some("Mozilla/5.0 (X11; Linux x86_64)"),
        );
        let arguments = text(&analyze(
            &tools(),
            &url,
            Scope::Playlist,
            &headers,
            Some(CookieBrowser::Firefox),
        ));
        assert_eq!(arguments[0], "--ignore-config");
        assert!(arguments.contains(&"--no-plugin-dirs".to_owned()));
        assert!(arguments.contains(&"--yes-playlist".to_owned()));
        assert!(arguments.contains(&"deno:/opt/tresse/deno".to_owned()));
        assert!(arguments.contains(&"Referer:https://www.youtube.com/".to_owned()));
        assert!(arguments.contains(&"User-Agent:Mozilla/5.0 (X11; Linux x86_64)".to_owned()));
        let browser = arguments.iter().position(|a| a == "--cookies-from-browser");
        assert_eq!(arguments[browser.unwrap() + 1], "firefox");
        assert_eq!(arguments[arguments.len() - 2], "--");
        assert_eq!(arguments[arguments.len() - 1], url.as_str());
    }

    #[test]
    fn download_writes_work_files_under_a_technical_name() {
        let url = HttpUrl::parse("https://youtu.be/abc").unwrap();
        let save_dir = std::env::temp_dir().join("100% vidéos");
        let options = options(MediaQuality::P720, Compatibility::Compatible);
        let spec = DownloadSpec {
            id: id(),
            url: &url,
            save_dir: &save_dir,
            temp_dir: None,
            options: &options,
            connections: ConnectionCount::new(16).unwrap(),
            speed_limit: SpeedLimit::from_bytes_per_second(500_000),
            headers: &PageHeaders::default(),
            cookies: None,
            origin: OriginNote::MarkOnly,
        };
        let arguments = text(&download(&tools(), &spec).unwrap());
        let template = format!(
            "{}{}tresse-8111111111111111.%(ext)s",
            save_dir.to_str().unwrap().replace('%', "%%"),
            std::path::MAIN_SEPARATOR
        );
        let output = arguments.iter().position(|a| a == "-o").unwrap();
        assert_eq!(arguments[output + 1], template);
        let fragments = arguments.iter().position(|a| a == "-N").unwrap();
        assert_eq!(
            arguments[fragments + 1],
            "8",
            "16 connexions -> 8 fragments"
        );
        let limit = arguments.iter().position(|a| a == "-r").unwrap();
        assert_eq!(arguments[limit + 1], "500000");
        assert!(
            !arguments.iter().any(|a| a.starts_with("--cookies")),
            "pas de cookies sans choix explicite"
        );
        assert_eq!(arguments[arguments.len() - 1], url.as_str());
    }

    #[test]
    fn a_directory_that_yt_dlp_would_expand_is_refused() {
        let url = HttpUrl::parse("https://youtu.be/abc").unwrap();
        let options = options(MediaQuality::Best, Compatibility::Compatible);
        let save_dir = Path::new("/home/a/$HOME/Vidéos");
        let spec = DownloadSpec {
            id: id(),
            url: &url,
            save_dir,
            temp_dir: None,
            options: &options,
            connections: ConnectionCount::DEFAULT,
            speed_limit: SpeedLimit::from_bytes_per_second(0),
            headers: &PageHeaders::default(),
            cookies: None,
            origin: OriginNote::MarkOnly,
        };
        assert!(matches!(
            download(&tools(), &spec),
            Err(MediaError::UnsupportedDirectory)
        ));
    }

    #[test]
    fn unsafe_user_agents_are_dropped() {
        for ua in [
            "Mozilla\r\nX-Injected: 1",
            "Agent\u{e9}",
            "",
            &"a".repeat(513),
        ] {
            let headers = PageHeaders::new(None, Some(ua));
            assert!(headers.arguments().is_empty(), "{ua:?}");
        }
    }

    /// ADR-0007 : aucune combinaison ne produit une option qui exécute une commande, met yt-dlp à
    /// jour, lit une configuration, une liste d'adresses ou désactive la vérification TLS.
    #[test]
    fn no_combination_ever_updates_yt_dlp_or_runs_a_command() {
        const FORBIDDEN: &[&str] = &[
            "-U",
            "--update",
            "--update-to",
            "--exec",
            "--exec-before-download",
            "--netrc-cmd",
            "--config-location",
            "--config-locations",
            "-a",
            "--batch-file",
            "--load-info-json",
            "--plugin-dirs",
            "--no-check-certificates",
            "--no-check-certificate",
            "--prefer-insecure",
            "--legacy-server-connect",
            "--enable-file-urls",
        ];
        let url = HttpUrl::parse("https://www.youtube.com/watch?v=-U").unwrap();
        let save_dir = std::env::temp_dir();
        let headers = PageHeaders::new(
            Some(HttpUrl::parse("https://exemple.org/--exec").unwrap()),
            Some("--exec"),
        );
        let qualities = [
            MediaQuality::Best,
            MediaQuality::P2160,
            MediaQuality::P1440,
            MediaQuality::P1080,
            MediaQuality::P720,
            MediaQuality::P480,
            MediaQuality::P360,
            MediaQuality::Mp3,
            MediaQuality::M4a,
        ];
        let mut all = Vec::new();
        for quality in qualities {
            for compatibility in [Compatibility::Compatible, Compatibility::BestQuality] {
                for subtitles in [Subtitles::None, Subtitles::EmbedFrEn] {
                    let options = MediaOptions {
                        quality,
                        compatibility,
                        subtitles,
                        title: Some(FileName::sanitize("-U --exec rm")),
                    };
                    let spec = DownloadSpec {
                        id: id(),
                        url: &url,
                        save_dir: &save_dir,
                        temp_dir: None,
                        options: &options,
                        connections: ConnectionCount::DEFAULT,
                        speed_limit: SpeedLimit::from_bytes_per_second(1),
                        headers: &headers,
                        cookies: Some(CookieBrowser::Chrome),
                        origin: OriginNote::MarkOnly,
                    };
                    all.push(text(&download(&tools(), &spec).unwrap()));
                }
            }
        }
        for scope in [Scope::Single, Scope::Playlist] {
            all.push(text(&analyze(&tools(), &url, scope, &headers, None)));
        }
        for arguments in &all {
            assert_eq!(arguments[0], "--ignore-config");
            let end = arguments.len() - 2;
            assert_eq!(arguments[end], "--", "-- juste avant l'adresse");
            for (index, argument) in arguments[..end].iter().enumerate() {
                let option = argument.split('=').next().unwrap_or_default();
                assert!(
                    !FORBIDDEN.contains(&option),
                    "option interdite {argument:?} en position {index}"
                );
            }
            assert_eq!(
                arguments.iter().filter(|a| *a == "--").count(),
                1,
                "un seul -- : rien après lui n'est une option"
            );
        }
    }
}
