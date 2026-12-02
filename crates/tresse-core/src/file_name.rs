//! Nom de fichier valide à la fois sous Windows et sous Linux (`docs/03-methodologie.md`, 6.6).

use std::fmt;
use std::str::FromStr;

use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::CoreError;
use crate::text::{is_bidi_control, is_control};

/// Nom de fichier (un seul composant de chemin) utilisable tel quel sous Windows et sous Linux.
///
/// Invariants garantis par [`FileName::new`] :
/// - non vide, 200 caractères et 240 octets UTF-8 au plus ;
/// - en forme normale NFC ;
/// - sans séparateur (`/`, `\`), caractère de contrôle, caractère de direction, ni caractère
///   interdit sous Windows (`< > : " | ? *`) ;
/// - sans espace ni point final (Windows les retirerait) ;
/// - différent des noms de périphériques réservés par Windows, avec ou sans extension.
///
/// La limite en octets vient de Linux (255 octets par nom) : 15 restent pour le suffixe d'un nom
/// déjà pris (` (999)`) et pour `.part`. Une unité UTF-16 ne compte jamais plus d'octets UTF-8 qu'un
/// caractère n'en occupe : la limite de Windows (255 unités UTF-16) est donc tenue aussi.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileName(String);

impl FileName {
    /// Nombre maximal de caractères (valeurs scalaires Unicode).
    pub const MAX_CHARS: usize = 200;
    /// Nombre maximal d'octets UTF-8.
    pub const MAX_BYTES: usize = 240;
    /// Nom donné quand il ne reste rien d'un nom proposé (vide, que des points...).
    pub const FALLBACK: &'static str = "telechargement";
    /// Extension gardée à la troncature si elle fait au plus ce nombre de caractères.
    pub const MAX_KEPT_EXTENSION_CHARS: usize = 20;

    /// Valide un nom tel quel, sans le transformer : un nom qui ne respecte pas toutes les règles
    /// est refusé (le nettoyage d'un nom quelconque est une autre opération).
    pub fn new(name: &str) -> Result<Self, CoreError> {
        if name.is_empty() {
            return Err(CoreError::FileNameEmpty);
        }
        // Octets d'abord : borne le coût des parcours suivants.
        if name.len() > Self::MAX_BYTES || name.chars().count() > Self::MAX_CHARS {
            return Err(CoreError::FileNameTooLong);
        }
        if name.chars().any(is_forbidden) {
            return Err(CoreError::FileNameForbiddenCharacter);
        }
        if name.ends_with([' ', '.']) {
            return Err(CoreError::FileNameTrailingDotOrSpace);
        }
        if !is_nfc(name) {
            return Err(CoreError::FileNameNotNfc);
        }
        if is_reserved_on_windows(name) {
            return Err(CoreError::FileNameReserved);
        }
        Ok(Self(name.to_owned()))
    }

    /// Le nom.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Fait un nom valide de n'importe quel texte (nom donné par le serveur, titre de page,
    /// saisie), dans l'ordre de la section 6.6 :
    /// 1. dernier composant (après le dernier `/` ou `\`) ;
    /// 2. caractères de contrôle et de direction retirés, puis forme NFC (dans cet ordre : retirer
    ///    un caractère peut rapprocher deux caractères qui se composent) ;
    /// 3. caractères interdits sous Windows remplacés par `_` ;
    /// 4. espaces et points finaux retirés ; un nom vide devient [`FileName::FALLBACK`] ;
    /// 5. `_` devant un nom réservé par Windows ;
    /// 6. troncature à 200 caractères et 240 octets, en gardant une extension de 20 caractères au
    ///    plus, puis nouveau retrait des espaces et points finaux.
    ///
    /// Idempotent : un nom déjà valide revient inchangé.
    pub fn sanitize(text: &str) -> Self {
        let candidate = clean(text);
        // `clean` donne toujours un nom valide (tests de propriétés et fuzzing) ; le repli
        // protège quand même l'invariant si une règle venait à diverger.
        Self::new(&candidate).unwrap_or_else(|_| Self(Self::FALLBACK.to_owned()))
    }

    /// Extension : ce qui suit le dernier point, sans lui. Aucune pour `archive` ni pour un nom
    /// qui commence par son seul point (`.bashrc`).
    pub fn extension(&self) -> Option<&str> {
        match self.0.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => Some(extension),
            _ => None,
        }
    }
}

/// Séparateur, contrôle, direction ou caractère interdit dans un nom sous Windows.
fn is_forbidden(c: char) -> bool {
    is_control(c) || is_bidi_control(c) || matches!(c, '/' | '\\') || is_windows_forbidden(c)
}

/// Caractères interdits dans un nom sous Windows, hors séparateurs.
fn is_windows_forbidden(c: char) -> bool {
    matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

/// Étapes de [`FileName::sanitize`], sans la validation finale.
fn clean(text: &str) -> String {
    let last = text.rsplit(['/', '\\']).next().unwrap_or_default();
    let visible: String = last
        .chars()
        .filter(|&c| !is_control(c) && !is_bidi_control(c))
        .collect();
    let mut name: String = visible
        .nfc()
        .map(|c| if is_windows_forbidden(c) { '_' } else { c })
        .collect();
    trim_end_dots_and_spaces(&mut name);
    if name.is_empty() {
        return FileName::FALLBACK.to_owned();
    }
    if is_reserved_on_windows(&name) {
        name.insert(0, '_');
    }
    truncate_keeping_extension(&mut name);
    trim_end_dots_and_spaces(&mut name);
    if name.is_empty() {
        return FileName::FALLBACK.to_owned();
    }
    name
}

fn trim_end_dots_and_spaces(name: &mut String) {
    let kept = name.trim_end_matches([' ', '.']).len();
    name.truncate(kept);
}

/// Coupe à 200 caractères et 240 octets ; garde l'extension si elle fait 20 caractères au plus
/// (sinon elle est coupée comme le reste).
fn truncate_keeping_extension(name: &mut String) {
    if name.len() <= FileName::MAX_BYTES && name.chars().count() <= FileName::MAX_CHARS {
        return;
    }
    let extension = match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && extension.chars().count() <= FileName::MAX_KEPT_EXTENSION_CHARS =>
        {
            Some(extension.to_owned())
        }
        _ => None,
    };
    let (extension_chars, extension_bytes) = extension
        .as_deref()
        .map_or((0, 0), |e| (e.chars().count() + 1, e.len() + 1));
    let stem_end = extension
        .as_deref()
        .map_or(name.len(), |e| name.len() - e.len() - 1);
    let budget_chars = FileName::MAX_CHARS - extension_chars;
    let budget_bytes = FileName::MAX_BYTES - extension_bytes;
    let mut kept = String::with_capacity(FileName::MAX_BYTES);
    for (count, c) in name.get(..stem_end).unwrap_or_default().chars().enumerate() {
        if count + 1 > budget_chars || kept.len() + c.len_utf8() > budget_bytes {
            break;
        }
        kept.push(c);
    }
    if let Some(extension) = extension {
        kept.push('.');
        kept.push_str(&extension);
    }
    *name = kept;
}

/// Noms de périphériques réservés par Windows, quelle que soit la casse et avec ou sans extension
/// (`NUL.tar.gz` compris) : CON, PRN, AUX, NUL, COM0 à COM9, LPT0 à LPT9, et COM ou LPT suivis
/// de U+00B9, U+00B2 ou U+00B3, que Windows compte comme des chiffres. La comparaison porte sur la
/// partie qui précède le premier point, espaces finales retirées (`CON .txt` est réservé).
fn is_reserved_on_windows(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let Some(number) = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
    else {
        return false;
    };
    let mut chars = number.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
    )
}

impl fmt::Display for FileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for FileName {
    type Err = CoreError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::new(name)
    }
}

impl AsRef<str> for FileName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use unicode_normalization::is_nfc;

    use super::FileName;
    use crate::CoreError;

    #[test]
    fn accepts_ordinary_hidden_multi_extension_and_international_names() {
        for name in [
            "rapport.pdf",
            ".bashrc",
            "archive.tar.gz",
            "photo de groupe (2).jpg",
            " espace au début.txt",
            "CONSOLE.txt",
            "COM10",
            "LPT",
            "x.CON",
            "nul_",
            // Arabe, chinois, emoji, lettre accentuée précomposée (NFC).
            "\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.pdf",
            "\u{62a5}\u{544a}.docx",
            "\u{1f4c4} notes.txt",
            "r\u{e9}sum\u{e9}.odt",
        ] {
            assert_eq!(
                FileName::new(name).map(|n| n.to_string()),
                Ok(name.to_owned())
            );
        }
    }

    #[test]
    fn refuses_the_empty_name() {
        assert_eq!(FileName::new(""), Err(CoreError::FileNameEmpty));
    }

    #[test]
    fn refuses_separators_and_characters_forbidden_on_windows() {
        for name in [
            "dossier/fichier.txt",
            "dossier\\fichier.txt",
            "a<b",
            "a>b",
            "c:fichier",
            "\"cite\".txt",
            "a|b",
            "quoi?.txt",
            "*.txt",
        ] {
            assert_eq!(
                FileName::new(name),
                Err(CoreError::FileNameForbiddenCharacter),
                "{name:?}"
            );
        }
    }

    #[test]
    fn refuses_control_and_direction_characters() {
        for name in [
            "a\u{0}b",
            "a\tb",
            "a\u{1f}b",
            "a\u{7f}b",
            "a\u{9f}b",
            "a\u{200e}b",
            "rapport\u{202e}fdp.exe",
            "a\u{2066}b",
            "a\u{2069}b",
        ] {
            assert_eq!(
                FileName::new(name),
                Err(CoreError::FileNameForbiddenCharacter),
                "{name:?}"
            );
        }
    }

    #[test]
    fn refuses_trailing_dots_and_spaces() {
        for name in ["a.", "a ", ".", "..", " ", "fichier.txt. ", "fichier.txt ."] {
            assert_eq!(
                FileName::new(name),
                Err(CoreError::FileNameTrailingDotOrSpace),
                "{name:?}"
            );
        }
    }

    #[test]
    fn refuses_windows_device_names_with_or_without_extension() {
        for name in [
            "CON",
            "con",
            "Con.txt",
            "PRN.log",
            "aux",
            "NUL.tar.gz",
            "COM0",
            "COM1",
            "com9.dat",
            "LPT1",
            "lpt9.log",
            "COM\u{b9}",
            "LPT\u{b2}.txt",
            "lpt\u{b3}",
            "CON .txt",
        ] {
            assert_eq!(
                FileName::new(name),
                Err(CoreError::FileNameReserved),
                "{name:?}"
            );
        }
    }

    #[test]
    fn refuses_a_name_that_is_not_in_nfc() {
        // "e" suivi de l'accent combinant : la forme NFC est U+00E9.
        assert_eq!(
            FileName::new("re\u{301}sume\u{301}.odt"),
            Err(CoreError::FileNameNotNfc)
        );
    }

    #[test]
    fn counts_characters_and_bytes_at_their_limits() {
        let ascii = "a".repeat(FileName::MAX_CHARS);
        assert!(FileName::new(&ascii).is_ok());
        assert_eq!(
            FileName::new(&format!("{ascii}a")),
            Err(CoreError::FileNameTooLong)
        );
        // Chinois : 3 octets par caractère, 80 tiennent dans 240 octets.
        let chinese = "\u{62a5}".repeat(80);
        assert!(FileName::new(&chinese).is_ok());
        assert_eq!(
            FileName::new(&format!("{chinese}\u{62a5}")),
            Err(CoreError::FileNameTooLong)
        );
        // Emoji : 4 octets par caractère (et 2 unités UTF-16).
        let emoji = "\u{1f4c4}".repeat(60);
        assert!(FileName::new(&emoji).is_ok());
        assert_eq!(
            FileName::new(&format!("{emoji}\u{1f4c4}")),
            Err(CoreError::FileNameTooLong)
        );
    }

    #[test]
    fn finds_the_extension_after_the_last_dot() {
        let extension = |name: &str| FileName::new(name).unwrap().extension().map(str::to_owned);
        assert_eq!(extension("archive.tar.gz").as_deref(), Some("gz"));
        assert_eq!(extension("Rapport.PDF").as_deref(), Some("PDF"));
        assert_eq!(extension(".bashrc"), None);
        assert_eq!(extension("archive"), None);
        assert_eq!(extension("..config.json").as_deref(), Some("json"));
    }

    #[test]
    fn sanitize_follows_the_rules_of_section_6_6() {
        let cases = [
            ("rapport.pdf", "rapport.pdf"),
            ("../../etc/passwd", "passwd"),
            ("C:\\Windows\\system32\\cmd.exe", "cmd.exe"),
            ("dossier/", FileName::FALLBACK),
            ("", FileName::FALLBACK),
            ("   ...  ", FileName::FALLBACK),
            ("a<b>c:d\"e|f?g*h.txt", "a_b_c_d_e_f_g_h.txt"),
            ("rapport\u{202e}fdp.exe", "rapportfdp.exe"),
            ("nom\u{0}\u{1f}\u{7f}\u{9f}.txt", "nom.txt"),
            ("re\u{301}sume\u{301}.odt", "r\u{e9}sum\u{e9}.odt"),
            // Le contrôle retiré rapproche "e" et l'accent combinant : ils se composent.
            ("e\u{0}\u{301}.txt", "\u{e9}.txt"),
            ("fichier.txt. . ", "fichier.txt"),
            ("CON", "_CON"),
            ("CON.", "_CON"),
            ("nul.tar.gz", "_nul.tar.gz"),
            ("COM1.txt", "_COM1.txt"),
            ("LPT\u{b9}", "_LPT\u{b9}"),
            (
                "\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.pdf",
                "\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.pdf",
            ),
            ("\u{62a5}\u{544a}.docx", "\u{62a5}\u{544a}.docx"),
            ("\u{1f4c4} notes.txt", "\u{1f4c4} notes.txt"),
        ];
        for (text, expected) in cases {
            assert_eq!(FileName::sanitize(text).as_str(), expected, "{text:?}");
        }
    }

    #[test]
    fn new_06_control_and_direction_characters_are_removed_and_names_are_nfc() {
        let name = FileName::sanitize("facture\u{202e}fdp.exe\u{200f}\u{0}");
        assert_eq!(name.as_str(), "facturefdp.exe");
        let decomposed = FileName::sanitize("e\u{301}te\u{301}.txt");
        assert_eq!(decomposed.as_str(), "\u{e9}t\u{e9}.txt");
        assert!(unicode_normalization::is_nfc(decomposed.as_str()));
    }

    #[test]
    fn sanitize_truncates_but_keeps_a_short_extension() {
        let long = format!("{}.pdf", "a".repeat(300));
        let name = FileName::sanitize(&long);
        // 200 caractères en tout : 196 pour le nom, 4 pour ".pdf".
        assert_eq!(name.as_str(), format!("{}.pdf", "a".repeat(196)));
        assert_eq!(name.as_str().chars().count(), FileName::MAX_CHARS);

        // Chinois : la limite d'octets (240) arrive avant celle des caractères.
        let chinese = format!("{}.pdf", "\u{62a5}".repeat(100));
        let name = FileName::sanitize(&chinese);
        assert_eq!(name.as_str(), format!("{}.pdf", "\u{62a5}".repeat(78)));
        assert!(name.as_str().len() <= FileName::MAX_BYTES);

        // Extension de plus de 20 caractères : coupée avec le reste.
        let odd = format!("{}.{}", "a".repeat(300), "b".repeat(25));
        assert_eq!(FileName::sanitize(&odd).as_str(), "a".repeat(200));

        // Une coupe qui finit sur un point ou une espace est nettoyée (" zzz..." n'est pas une
        // extension gardée : plus de 20 caractères).
        let dots = format!("{}. {}", "a".repeat(198), "z".repeat(30));
        assert_eq!(FileName::sanitize(&dots).as_str(), "a".repeat(198));

        // Extension qui commence par une lettre de deux octets : gardée entière.
        let accented = format!("{}.\u{e9}t\u{e9}", "a".repeat(300));
        assert_eq!(
            FileName::sanitize(&accented).as_str(),
            format!("{}.\u{e9}t\u{e9}", "a".repeat(196))
        );

        // Lettres de deux octets : la limite de 240 octets est atteinte exactement.
        let exact = format!("{}.pdf", "\u{e9}".repeat(200));
        let name = FileName::sanitize(&exact);
        assert_eq!(name.as_str(), format!("{}.pdf", "\u{e9}".repeat(118)));
        assert_eq!(name.as_str().len(), FileName::MAX_BYTES);
        let as_ref: &str = name.as_ref();
        assert_eq!(as_ref, name.as_str());
    }

    #[test]
    fn sanitize_returns_a_valid_name_unchanged() {
        for name in [
            "rapport.pdf",
            ".bashrc",
            "CONSOLE.txt",
            "\u{1f4c4} notes.txt",
        ] {
            assert_eq!(FileName::sanitize(name), FileName::new(name).unwrap());
        }
    }

    proptest! {
        #[test]
        fn sanitize_always_yields_a_valid_name_without_the_fallback(chars in prop::collection::vec(any::<char>(), 0..400)) {
            let text: String = chars.into_iter().collect();
            let cleaned = super::clean(&text);
            prop_assert!(FileName::new(&cleaned).is_ok(), "{:?} -> {:?}", text, cleaned);
        }

        #[test]
        fn sanitize_is_idempotent(chars in prop::collection::vec(any::<char>(), 0..400)) {
            let text: String = chars.into_iter().collect();
            let once = FileName::sanitize(&text);
            prop_assert_eq!(FileName::sanitize(once.as_str()), once);
        }

        #[test]
        fn sanitize_keeps_plausible_long_names_valid(name in "[a-zA-Z0-9 _().\\-\u{e9}\u{62a5}\u{1f4c4}<>:|?*/]{0,600}") {
            let sanitized = FileName::sanitize(&name);
            prop_assert!(FileName::new(sanitized.as_str()).is_ok());
            prop_assert!(!sanitized.as_str().is_empty());
        }
    }

    proptest! {
        #[test]
        fn plausible_names_are_accepted_exactly_when_the_rules_allow(name in "[a-zA-Z0-9 _().\\-\u{e9}\u{62a5}\u{1f4c4}]{1,120}") {
            let reserved_stem = {
                let stem = name.split('.').next().unwrap_or_default().trim_end_matches(' ');
                let upper = stem.to_ascii_uppercase();
                ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
                    || ((upper.starts_with("COM") || upper.starts_with("LPT"))
                        && upper.len() == 4
                        && upper.as_bytes()[3].is_ascii_digit())
            };
            let expected_ok = name.len() <= FileName::MAX_BYTES
                && !name.ends_with([' ', '.'])
                && !reserved_stem;
            prop_assert_eq!(FileName::new(&name).is_ok(), expected_ok, "{:?}", name);
        }

        #[test]
        fn any_accepted_name_keeps_every_invariant(chars in prop::collection::vec(any::<char>(), 0..260)) {
            let text: String = chars.into_iter().collect();
            if let Ok(name) = FileName::new(&text) {
                let name = name.as_str();
                prop_assert_eq!(name, text.as_str());
                prop_assert!(!name.is_empty());
                prop_assert!(name.chars().count() <= FileName::MAX_CHARS);
                prop_assert!(name.len() <= FileName::MAX_BYTES);
                prop_assert!(name.encode_utf16().count() <= 255);
                prop_assert!(!name.contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*']));
                prop_assert!(!name.chars().any(char::is_control));
                prop_assert!(!name.ends_with([' ', '.']));
                prop_assert!(is_nfc(name));
                prop_assert_eq!(FileName::new(name), Ok(FileName(name.to_owned())));
            }
        }
    }
}
