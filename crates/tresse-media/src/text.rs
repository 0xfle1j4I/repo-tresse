//! Textes venus de yt-dlp (titres, messages) : nettoyés avant d'être gardés ou affichés.

use tresse_core::text::{is_bidi_control, is_control};

/// Retire les caractères de contrôle et de direction (Trojan Source), remplace retours à la ligne
/// et tabulations par une espace, resserre les espaces, retire celles des bords, et coupe à
/// `max_chars` caractères.
pub(crate) fn clean_text(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0_usize;
    let mut pending_space = false;
    for c in text.chars() {
        if count >= max_chars {
            break;
        }
        let c = if matches!(c, '\n' | '\r' | '\t') {
            ' '
        } else {
            c
        };
        if is_control(c) || is_bidi_control(c) {
            continue;
        }
        if c.is_whitespace() {
            pending_space = count > 0;
            continue;
        }
        if pending_space {
            if count + 1 >= max_chars {
                break;
            }
            out.push(' ');
            count += 1;
            pending_space = false;
        }
        out.push(c);
        count += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::clean_text;

    #[test]
    fn controls_and_direction_marks_are_removed_and_spaces_collapsed() {
        assert_eq!(
            clean_text("  Un\t\ttitre\r\n\u{202e}piege\u{7}  ", 100),
            "Un titre piege"
        );
        assert_eq!(clean_text("\u{0}\u{9f}\u{2066}", 100), "");
    }

    #[test]
    fn length_is_bounded_in_characters() {
        assert_eq!(clean_text(&"é".repeat(50), 10), "é".repeat(10));
        assert_eq!(clean_text("abc def", 4), "abc");
        assert_eq!(clean_text("abc def", 5), "abc d");
    }
}
