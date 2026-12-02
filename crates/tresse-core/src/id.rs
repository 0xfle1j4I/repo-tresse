//! Identifiant d'un téléchargement.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

use crate::CoreError;

/// Identifiant d'un téléchargement : un UUID non nul.
///
/// Le service le tire au hasard (`Uuid::new_v4`) à la création et ne le réutilise jamais ; le
/// domaine, sans entrée-sortie, se contente de le valider et de le comparer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DownloadId(Uuid);

impl DownloadId {
    /// Longueur de la forme texte (avec tirets) : `7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33`.
    pub const TEXT_LEN: usize = 36;

    /// Enveloppe un UUID ; refuse l'UUID nul, qui sert souvent de valeur par défaut.
    pub fn from_uuid(uuid: Uuid) -> Result<Self, CoreError> {
        if uuid.is_nil() {
            Err(CoreError::InvalidDownloadId)
        } else {
            Ok(Self(uuid))
        }
    }

    /// Lit la forme texte avec tirets (36 caractères, majuscules ou minuscules) ; refuse les
    /// autres écritures d'un UUID (sans tirets, entre accolades, `urn:uuid:`).
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        if text.len() != Self::TEXT_LEN {
            return Err(CoreError::InvalidDownloadId);
        }
        let uuid = Uuid::try_parse(text).map_err(|_| CoreError::InvalidDownloadId)?;
        Self::from_uuid(uuid)
    }

    /// UUID sous-jacent.
    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl fmt::Display for DownloadId {
    /// Forme texte avec tirets, en minuscules (celle du contrat).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.hyphenated(), f)
    }
}

impl FromStr for DownloadId {
    type Err = CoreError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::DownloadId;
    use crate::CoreError;

    #[test]
    fn parses_the_hyphenated_form_and_prints_it_in_lowercase() {
        let id = DownloadId::parse("7F3C0D2E-5B1A-4C8E-9F60-2D4B8A1E9C33").unwrap();
        assert_eq!(id.to_string(), "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33");
        assert_eq!(id, "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33".parse().unwrap());
    }

    #[test]
    fn refuses_the_nil_uuid_and_every_other_spelling() {
        for text in [
            "",
            "00000000-0000-0000-0000-000000000000",
            "7f3c0d2e5b1a4c8e9f602d4b8a1e9c33",
            "{7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33}",
            "urn:uuid:7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33",
            "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c3g",
            "7f3c0d2e-5b1a-4c8e-9f60_2d4b8a1e9c33",
            " 7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c3",
        ] {
            assert_eq!(
                DownloadId::parse(text),
                Err(CoreError::InvalidDownloadId),
                "{text:?}"
            );
        }
        assert_eq!(
            DownloadId::from_uuid(Uuid::nil()),
            Err(CoreError::InvalidDownloadId)
        );
    }

    #[test]
    fn round_trips_through_its_text_form() {
        let uuid = Uuid::from_u128(0x7f3c_0d2e_5b1a_4c8e_9f60_2d4b_8a1e_9c33);
        let id = DownloadId::from_uuid(uuid).unwrap();
        assert_eq!(DownloadId::parse(&id.to_string()), Ok(id));
        assert_eq!(id.as_uuid(), uuid);
    }
}
