//! Empreintes SHA-256 (MED-10 à MED-12) : lecture des fichiers d'empreintes publiés avec les
//! versions des outils (`cargo xtask update-tools`), et type [`Sha256`] du manifeste `tools.toml`.

use std::fmt;
use std::str::FromStr;

/// Empreinte SHA-256.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256([u8; 32]);

impl Sha256 {
    /// Empreinte de 32 octets.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Octets.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl FromStr for Sha256 {
    type Err = InvalidSha256;

    /// 64 chiffres hexadécimaux, majuscules ou minuscules.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.as_bytes();
        if digits.len() != 64 {
            return Err(InvalidSha256);
        }
        let (pairs, _) = digits.as_chunks::<2>();
        let mut bytes = [0_u8; 32];
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            let (Some(high), Some(low)) = (hex_value(*high), hex_value(*low)) else {
                return Err(InvalidSha256);
            };
            *byte = (high << 4) | low;
        }
        Ok(Self(bytes))
    }
}

const fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

impl fmt::Display for Sha256 {
    /// 64 chiffres hexadécimaux en minuscules.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256({self})")
    }
}

/// Texte qui n'est pas une empreinte SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("empreinte SHA-256 invalide (64 chiffres hexadécimaux attendus)")]
pub struct InvalidSha256;

/// Trouve l'empreinte de `asset` dans un fichier d'empreintes : ligne `empreinte  nom` (format de
/// `sha256sum`, `*` devant le nom toléré), sinon fichier qui ne contient qu'une seule empreinte
/// (format de Deno). Plusieurs empreintes sans ligne pour ce nom : refus de deviner.
pub fn find(text: &str, asset: &str) -> Option<Sha256> {
    for line in text.lines() {
        let named = line
            .split_whitespace()
            .map(|token| token.trim_start_matches('*'))
            .any(|name| name.eq_ignore_ascii_case(asset));
        if named && let Some(hash) = hashes(line).next() {
            return Some(hash);
        }
    }
    let mut all = hashes(text);
    match (all.next(), all.next()) {
        (Some(hash), None) => Some(hash),
        _ => None,
    }
}

/// Empreintes d'un texte : suites de 64 chiffres hexadécimaux bornées par des caractères qui ne
/// sont ni des lettres, ni des chiffres, ni `_` (comme `\b[0-9a-fA-F]{64}\b`).
fn hashes(text: &str) -> impl Iterator<Item = Sha256> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter_map(|word| word.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::{Sha256, find};

    const HASH_A: &str = "2353c41981c5c35e747a262b8d37fbc52d77a42669f754456a841ecd8eee2262";
    const HASH_B: &str = "01e6b86d4a9405d775a783b8be82e2d48d6e4a1784347a568764502556121a3d";

    fn hash(text: &str) -> Sha256 {
        text.parse().unwrap()
    }

    #[test]
    fn med_10_finds_the_line_of_the_exact_asset() {
        let sums = format!(
            "{HASH_A}  ffmpeg-master-latest-win64-gpl.zip\n{HASH_B}  ffmpeg-master-latest-win64-gpl-shared.zip\n"
        );

        assert_eq!(
            find(&sums, "ffmpeg-master-latest-win64-gpl-shared.zip"),
            Some(hash(HASH_B))
        );
        assert_eq!(
            find(&sums, "ffmpeg-master-latest-win64-gpl.zip"),
            Some(hash(HASH_A))
        );
        assert_eq!(
            find(&format!("{HASH_B} *yt-dlp.exe\n"), "yt-dlp.exe"),
            Some(hash(HASH_B))
        );
    }

    #[test]
    fn med_11_accepts_a_file_with_a_single_hash_in_another_layout() {
        // Format publié par Deno (sortie de Get-FileHash).
        let sums = format!(
            "\r\nAlgorithm : SHA256\r\nHash      : {}\r\nPath      : C:\\a\\deno.zip\r\n",
            HASH_A.to_uppercase()
        );

        assert_eq!(
            find(&sums, "deno-x86_64-pc-windows-msvc.zip"),
            Some(hash(HASH_A))
        );
    }

    #[test]
    fn med_12_refuses_to_guess_between_several_hashes() {
        assert_eq!(
            find(&format!("{HASH_A}  a.zip\n{HASH_B}  b.zip"), "c.zip"),
            None
        );
        assert_eq!(find("", "c.zip"), None);
        // 65 chiffres : pas une empreinte.
        assert_eq!(find(&format!("{HASH_A}0  c.zip"), "c.zip"), None);
    }

    #[test]
    fn hashes_round_trip_in_lowercase() {
        let upper = hash(&HASH_A.to_uppercase());
        assert_eq!(upper.to_string(), HASH_A);
        assert_eq!(format!("{upper:?}"), format!("Sha256({HASH_A})"));
        let short = HASH_A.get(..63).unwrap();
        for bad in [
            "",
            "zz",
            short,
            &format!("{HASH_A}0"),
            &HASH_A.replace('2', "g"),
        ] {
            assert!(bad.parse::<Sha256>().is_err(), "{bad:?}");
        }
    }
}
