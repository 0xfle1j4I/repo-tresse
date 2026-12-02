//! Classes de caractères partagées par les types qui reçoivent du texte venu de l'extérieur.

/// Caractère de contrôle : U+0000 à U+001F, U+007F à U+009F.
pub fn is_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// Caractère de direction, qui peut maquiller un texte affiché (Trojan Source, T1036.002) :
/// U+200E, U+200F, U+202A à U+202E, U+2066 à U+2069.
pub fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
mod tests {
    use super::{is_bidi_control, is_control};

    #[test]
    fn control_class_covers_c0_del_and_c1_only() {
        for c in ['\u{0}', '\u{9}', '\u{1f}', '\u{7f}', '\u{85}', '\u{9f}'] {
            assert!(is_control(c), "{c:?}");
        }
        for c in [' ', 'a', '\u{a0}', '\u{e9}', '\u{200e}'] {
            assert!(!is_control(c), "{c:?}");
        }
    }

    #[test]
    fn bidi_class_covers_marks_embeddings_overrides_and_isolates() {
        for c in [
            '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
        ] {
            assert!(is_bidi_control(c), "{c:?}");
        }
        for c in ['\u{200b}', '\u{2065}', '\u{206a}', '\u{202f}', 'a'] {
            assert!(!is_bidi_control(c), "{c:?}");
        }
    }
}
