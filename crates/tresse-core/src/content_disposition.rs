//! Analyse de l'en-tête `Content-Disposition` (RFC 6266), écrite à la main et bornée.
//!
//! `filename*` (RFC 8187 : `charset'langue'octets-encodés`, UTF-8 ou ISO-8859-1) l'emporte sur
//! `filename` ; une valeur entre guillemets accepte les échappements `\x`. Le nom rendu est brut :
//! l'appelant le passe à [`crate::FileName::sanitize`].

/// Longueur maximale d'en-tête analysée ; au-delà, l'en-tête est ignoré.
pub const MAX_HEADER_LEN: usize = 8 * 1024;

/// Type de disposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Disposition {
    /// `attachment` : à enregistrer.
    Attachment,
    /// `inline` ou autre : à afficher.
    Inline,
}

/// En-tête analysé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentDisposition {
    /// Type.
    pub disposition: Disposition,
    /// Nom proposé (brut, à nettoyer), `filename*` d'abord.
    pub file_name: Option<String>,
}

/// Analyse l'en-tête ; `None` s'il est vide ou trop long.
pub fn parse(header: &str) -> Option<ContentDisposition> {
    if header.len() > MAX_HEADER_LEN {
        return None;
    }
    let mut parts = Splitter::new(header);
    let kind = parts.next()?.trim();
    if kind.is_empty() {
        return None;
    }
    let disposition = if kind.eq_ignore_ascii_case("attachment") {
        Disposition::Attachment
    } else {
        Disposition::Inline
    };
    let mut plain = None;
    let mut extended = None;
    for part in parts {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if name.eq_ignore_ascii_case("filename*") {
            extended = extended.or_else(|| decode_extended(value));
        } else if name.eq_ignore_ascii_case("filename") {
            plain = plain.or_else(|| Some(unquote(value)));
        }
    }
    let file_name = extended.or(plain).filter(|name| !name.is_empty());
    Some(ContentDisposition {
        disposition,
        file_name,
    })
}

/// Découpe sur `;` hors des guillemets.
struct Splitter<'a> {
    rest: Option<&'a str>,
}

impl<'a> Splitter<'a> {
    const fn new(text: &'a str) -> Self {
        Self { rest: Some(text) }
    }
}

impl<'a> Iterator for Splitter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let text = self.rest?;
        let mut quoted = false;
        let mut escaped = false;
        for (index, c) in text.char_indices() {
            if escaped {
                escaped = false;
            } else if quoted && c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = !quoted;
            } else if c == ';' && !quoted {
                self.rest = text.get(index + 1..);
                return text.get(..index);
            }
        }
        self.rest = None;
        Some(text)
    }
}

/// Valeur simple : jeton, ou chaîne entre guillemets avec échappements.
fn unquote(value: &str) -> String {
    let Some(inner) = value.strip_prefix('"') else {
        return value.to_owned();
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '"' => break,
            other => out.push(other),
        }
    }
    out
}

/// `charset'langue'octets-encodés` (RFC 8187) ; jeu de caractères UTF-8 ou ISO-8859-1 seulement.
fn decode_extended(value: &str) -> Option<String> {
    let mut fields = value.splitn(3, '\'');
    let charset = fields.next()?.trim();
    let _language = fields.next()?;
    let encoded = fields.next()?;
    let bytes = percent_decode(encoded)?;
    if charset.eq_ignore_ascii_case("utf-8") {
        String::from_utf8(bytes).ok()
    } else if charset.eq_ignore_ascii_case("iso-8859-1") {
        Some(bytes.into_iter().map(char::from).collect())
    } else {
        None
    }
}

/// Décodage `%XX` ; `None` sur une séquence mal formée.
fn percent_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = hex(bytes.next()?)?;
            let low = hex(bytes.next()?)?;
            out.push(high << 4 | low);
        } else {
            out.push(byte);
        }
    }
    Some(out)
}

const fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Dernier segment du chemin d'une adresse, décodé ; aucun si le chemin finit par `/`.
pub fn last_path_segment(path: &str) -> Option<String> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let last = path.rsplit('/').next()?;
    if last.is_empty() {
        return None;
    }
    let bytes = percent_decode(last)?;
    String::from_utf8(bytes)
        .ok()
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{ContentDisposition, Disposition, MAX_HEADER_LEN, last_path_segment, parse};

    fn name(header: &str) -> Option<String> {
        parse(header).and_then(|parsed| parsed.file_name)
    }

    #[test]
    fn reads_plain_quoted_and_extended_names() {
        assert_eq!(
            name("attachment; filename=rapport.pdf").as_deref(),
            Some("rapport.pdf")
        );
        assert_eq!(
            name("attachment; filename=\"rapport annuel.pdf\"").as_deref(),
            Some("rapport annuel.pdf")
        );
        assert_eq!(
            name("attachment; filename=\"a \\\"b\\\" c.txt\"").as_deref(),
            Some("a \"b\" c.txt")
        );
        assert_eq!(
            name("attachment; filename*=UTF-8''na%C3%AFve%20file.txt").as_deref(),
            Some("na\u{ef}ve file.txt")
        );
        assert_eq!(
            name("attachment; filename*=iso-8859-1'fr'r%E9sum%E9.pdf").as_deref(),
            Some("r\u{e9}sum\u{e9}.pdf")
        );
    }

    #[test]
    fn the_extended_name_wins_whatever_its_place() {
        let header = "attachment; filename*=UTF-8''%E2%82%AC-rates.pdf; filename=\"EUR-rates.pdf\"";
        assert_eq!(name(header).as_deref(), Some("\u{20ac}-rates.pdf"));
        let header = "attachment; filename=\"EUR-rates.pdf\"; filename*=UTF-8''%E2%82%AC-rates.pdf";
        assert_eq!(name(header).as_deref(), Some("\u{20ac}-rates.pdf"));
    }

    #[test]
    fn a_broken_extended_name_falls_back_to_the_plain_one() {
        for header in [
            "attachment; filename*=UTF-8''%ZZ.pdf; filename=simple.pdf",
            "attachment; filename*=koi8-r''%C1.pdf; filename=simple.pdf",
            "attachment; filename*=UTF-8''%FF%FE.pdf; filename=simple.pdf",
            "attachment; filename*=sans-apostrophes; filename=simple.pdf",
        ] {
            assert_eq!(name(header).as_deref(), Some("simple.pdf"), "{header}");
        }
    }

    #[test]
    fn the_length_limit_is_eight_kibibytes_inclusive() {
        assert_eq!(MAX_HEADER_LEN, 8192);
        let prefix = "attachment; filename=";
        let fits = format!("{prefix}{}", "a".repeat(MAX_HEADER_LEN - prefix.len()));
        assert_eq!(fits.len(), MAX_HEADER_LEN);
        assert!(name(&fits).is_some());
        let too_long = format!("{fits}a");
        assert_eq!(parse(&too_long), None);
    }

    #[test]
    fn percent_escapes_accept_both_letter_cases() {
        // %c3%a9 et %C3%A9 : "é" en UTF-8 ; %e9 : "é" en ISO-8859-1.
        assert_eq!(
            name("attachment; filename*=UTF-8''caf%c3%a9.txt").as_deref(),
            Some("caf\u{e9}.txt")
        );
        assert_eq!(
            name("attachment; filename*=UTF-8''caf%C3%A9.txt").as_deref(),
            Some("caf\u{e9}.txt")
        );
        assert_eq!(
            name("attachment; filename*=ISO-8859-1''caf%e9%fb.txt").as_deref(),
            Some("caf\u{e9}\u{fb}.txt")
        );
    }

    #[test]
    fn semicolons_inside_quotes_do_not_split() {
        assert_eq!(
            name("attachment; filename=\"a;b.txt\"; size=3").as_deref(),
            Some("a;b.txt")
        );
    }

    #[test]
    fn the_disposition_type_is_recognised() {
        assert_eq!(
            parse("Attachment"),
            Some(ContentDisposition {
                disposition: Disposition::Attachment,
                file_name: None
            })
        );
        assert_eq!(
            parse("inline; filename=page.html").map(|p| p.disposition),
            Some(Disposition::Inline)
        );
        assert_eq!(parse(""), None);
        assert_eq!(parse(&"a".repeat(super::MAX_HEADER_LEN + 1)), None);
    }

    #[test]
    fn the_last_path_segment_is_decoded() {
        assert_eq!(
            last_path_segment("/pub/debian-13%20netinst.iso?token=x#y").as_deref(),
            Some("debian-13 netinst.iso")
        );
        assert_eq!(last_path_segment("/dossier/"), None);
        assert_eq!(last_path_segment("/"), None);
        assert_eq!(last_path_segment("/f%ZZ.iso"), None);
    }

    proptest! {
        #[test]
        fn any_header_is_parsed_without_panicking(header in ".{0,300}") {
            let _ = parse(&header);
            let _ = last_path_segment(&header);
        }
    }
}
