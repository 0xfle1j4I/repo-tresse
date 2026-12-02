//! Règles pures utilisées par la simulation : adresses, noms, catégories, sites vidéo.
//!
//! Version simplifiée de ce que fera `tresse-core` en phase 1 (types `HttpUrl`, `FileName`) ; elle
//! suffit à refuser les mêmes entrées dès aujourd'hui.

use tresse_api::{ApiError, Category};

/// Longueur maximale d'une adresse (`docs/03-methodologie.md`, 3.4).
pub const MAX_URL_LEN: usize = 32 * 1024;
/// Longueur maximale d'un nom de fichier, en caractères.
pub const MAX_NAME_CHARS: usize = 200;

/// Adresse http(s) découpée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    /// Hôte en minuscules, sans identifiants ni port.
    pub host: String,
    /// Dernier segment du chemin, décodé et nettoyé (absent si le chemin finit par `/`).
    pub file_name: Option<String>,
}

/// Analyse une adresse saisie ou reçue : http ou https seulement, bornée, sans espace.
pub fn parse_http_url(text: &str) -> Result<ParsedUrl, ApiError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::invalid("url", "Indiquez une adresse."));
    }
    if text.len() > MAX_URL_LEN {
        return Err(ApiError::invalid(
            "url",
            "Adresse trop longue (32 Kio au plus).",
        ));
    }
    if text.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::invalid(
            "url",
            "L'adresse contient des espaces ou des caractères invisibles.",
        ));
    }
    let lower = text.to_ascii_lowercase();
    let scheme_len = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        return Err(ApiError::invalid(
            "url",
            "Seules les adresses http et https sont prises en charge.",
        ));
    };
    let rest = text.get(scheme_len..).unwrap_or_default();
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..authority_end).unwrap_or_default();
    let after = rest.get(authority_end..).unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let host = if let Some(inner) = host_port.strip_prefix('[') {
        inner.split(']').next().unwrap_or_default()
    } else {
        host_port.split(':').next().unwrap_or_default()
    }
    .to_ascii_lowercase();
    if host.is_empty() {
        return Err(ApiError::invalid(
            "url",
            "L'adresse ne contient pas de nom de serveur.",
        ));
    }
    let path = after.split(['?', '#']).next().unwrap_or_default();
    let file_name = path
        .rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
        .map(|segment| sanitize_file_name(&percent_decode(segment)));
    Ok(ParsedUrl { host, file_name })
}

/// Décode `%XX` ; une séquence invalide reste telle quelle ; octets non UTF-8 remplacés.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let decoded = (byte == b'%')
            .then(|| Some((hex(*bytes.get(index + 1)?)? << 4) | hex(*bytes.get(index + 2)?)?))
            .flatten();
        if let Some(value) = decoded {
            out.push(value);
            index += 3;
        } else {
            out.push(byte);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Caractère de direction (usurpation d'extension, MITRE T1036.002) ou de contrôle.
fn is_forbidden_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Nom sûr à la fois sous Windows et sous Linux (`docs/03-methodologie.md`, 6.6, sans la
/// normalisation NFC qui arrivera avec `tresse-core`).
pub fn sanitize_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !is_forbidden_char(*c))
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    let mut result = if trimmed.is_empty() {
        "telechargement".to_owned()
    } else {
        trimmed.to_owned()
    };
    let stem = result
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem
                .chars()
                .last()
                .is_some_and(|c| ('1'..='9').contains(&c)));
    if reserved {
        result.insert(0, '_');
    }
    if result.chars().count() > MAX_NAME_CHARS {
        let extension = extension_of(&result)
            .filter(|ext| ext.chars().count() <= 20)
            .map(str::to_owned);
        let keep = MAX_NAME_CHARS - extension.as_ref().map_or(0, |ext| ext.chars().count() + 1);
        let mut short: String = result.chars().take(keep).collect();
        if let Some(ext) = extension {
            short.push('.');
            short.push_str(&ext);
        }
        result = short;
    }
    result
}

/// Extension d'un nom, sans le point.
pub fn extension_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

/// Extensions par catégorie (liste d'IDM-REA, `FileCategories.cs`).
const GROUPS: [(Category, &[&str]); 6] = [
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

/// Catégorie d'un fichier d'après son extension (liste d'IDM-REA, `FileCategories.cs`).
pub fn category_of(name: &str) -> Category {
    let Some(ext) = extension_of(name).map(str::to_ascii_lowercase) else {
        return Category::Other;
    };
    GROUPS
        .iter()
        .find(|(_, extensions)| extensions.contains(&ext.as_str()))
        .map_or(Category::Other, |(category, _)| *category)
}

/// Nom du sous-dossier d'une catégorie (identique à IDM-REA).
pub fn category_folder(category: Category) -> &'static str {
    match category {
        Category::Videos => "Vidéos",
        Category::Music => "Musique",
        Category::Documents => "Documents",
        Category::Archives => "Archives",
        Category::Programs => "Programmes",
        Category::Images => "Images",
        Category::Other => "Autres",
    }
}

/// Liste des sites vidéo, partagée avec l'extension (T3.6) : `data/sites-video.json`.
const SITES_JSON: &str = include_str!("../data/sites-video.json");

/// Sites dont la page entière est confiée à yt-dlp, lus une fois depuis [`SITES_JSON`]. Un fichier
/// illisible donne une liste vide (un test vérifie qu'elle ne l'est pas).
fn media_sites() -> &'static [String] {
    static SITES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        serde_json::from_str::<serde_json::Value>(SITES_JSON)
            .ok()
            .and_then(|value| {
                value.get("sites")?.as_array().map(|sites| {
                    sites
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_ascii_lowercase)
                        .collect()
                })
            })
            .unwrap_or_default()
    });
    &SITES
}

/// Vrai pour un site vidéo connu (sous-domaines compris).
pub fn is_media_site(host: &str) -> bool {
    media_sites().iter().any(|site| {
        host == site
            || host
                .strip_suffix(site.as_str())
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// Vrai pour une liste de lecture de flux (HLS, DASH).
pub fn is_stream_name(name: &str) -> bool {
    extension_of(name)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("m3u8") || ext.eq_ignore_ascii_case("mpd"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_and_https_addresses_are_accepted() {
        assert!(parse_http_url("ftp://exemple.org/a.zip").is_err());
        assert!(parse_http_url("javascript:alert(1)").is_err());
        assert!(parse_http_url("https://exemple.org/a b.zip").is_err());
        assert!(parse_http_url("").is_err());
        let parsed =
            parse_http_url("HTTPS://user:pw@Exemple.ORG:8443/dossier/f%C3%A9vrier.pdf?jeton=1#x")
                .unwrap();
        assert_eq!(parsed.host, "exemple.org");
        assert_eq!(parsed.file_name.as_deref(), Some("février.pdf"));
    }

    #[test]
    fn ipv6_host_and_trailing_slash_are_handled() {
        let parsed = parse_http_url("http://[::1]:8080/").unwrap();
        assert_eq!(parsed.host, "::1");
        assert_eq!(parsed.file_name, None);
    }

    #[test]
    fn file_names_are_safe_on_both_systems() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name("C:\\Windows\\x.exe"), "x.exe");
        assert_eq!(
            sanitize_file_name("rapport\u{202E}fdp.exe"),
            "rapportfdp.exe"
        );
        assert_eq!(sanitize_file_name("a<b>c:d.txt"), "a_b_c_d.txt");
        assert_eq!(sanitize_file_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_file_name("com7"), "_com7");
        assert_eq!(sanitize_file_name("  ...  "), "telechargement");
        assert_eq!(sanitize_file_name("fin. . "), "fin");
        let long = format!("{}.mp4", "x".repeat(300));
        let short = sanitize_file_name(&long);
        assert_eq!(short.chars().count(), MAX_NAME_CHARS);
        assert_eq!(extension_of(&short), Some("mp4"));
    }

    #[test]
    fn categories_follow_the_extension_list() {
        assert_eq!(category_of("debian.ISO"), Category::Archives);
        assert_eq!(category_of("film.mkv"), Category::Videos);
        assert_eq!(category_of("installateur.msi"), Category::Programs);
        assert_eq!(category_of("sans-extension"), Category::Other);
        assert_eq!(category_of(".bashrc"), Category::Other);
    }

    #[test]
    fn shared_media_site_list_is_readable_and_clean() {
        // Le fichier est aussi lu par l'extension : il doit rester une liste d'hôtes simples.
        let sites = media_sites();
        assert!(sites.len() >= 30, "{}", sites.len());
        for site in sites {
            assert!(
                site.contains('.')
                    && site
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-".contains(c)),
                "{site}"
            );
        }
    }

    #[test]
    fn media_sites_include_subdomains_but_not_lookalikes() {
        assert!(is_media_site("www.youtube.com"));
        assert!(is_media_site("youtu.be"));
        assert!(!is_media_site("notyoutube.com"));
        assert!(!is_media_site("youtube.com.exemple.org"));
        assert!(is_stream_name("master.m3u8"));
    }

    #[test]
    fn percent_decoding_keeps_invalid_sequences() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }
}
