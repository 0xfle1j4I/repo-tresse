//! Nombre de connexions et limite de vitesse.

use std::num::NonZeroU64;

use crate::CoreError;

/// Connexions par téléchargement : de 1 à 16, 8 par défaut (comme IDM-REA).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectionCount(u8);

impl ConnectionCount {
    /// Minimum.
    pub const MIN: u8 = 1;
    /// Maximum.
    pub const MAX: u8 = 16;
    /// Valeur par défaut.
    pub const DEFAULT: Self = Self(8);

    /// Valide un nombre de connexions.
    pub const fn new(count: u8) -> Result<Self, CoreError> {
        if count >= Self::MIN && count <= Self::MAX {
            Ok(Self(count))
        } else {
            Err(CoreError::ConnectionCountOutOfRange {
                min: Self::MIN,
                max: Self::MAX,
            })
        }
    }

    /// Valeur.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for ConnectionCount {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<u32> for ConnectionCount {
    type Error = CoreError;

    /// Depuis un nombre plus large (réglages, base) : hors de 1 à 16, refusé.
    fn try_from(count: u32) -> Result<Self, Self::Error> {
        u8::try_from(count)
            .map_err(|_| CoreError::ConnectionCountOutOfRange {
                min: Self::MIN,
                max: Self::MAX,
            })
            .and_then(Self::new)
    }
}

/// Limite de vitesse globale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SpeedLimit {
    /// Aucune limite.
    #[default]
    Unlimited,
    /// Octets par seconde, au plus.
    BytesPerSecond(NonZeroU64),
}

impl SpeedLimit {
    /// Depuis la forme des réglages, où 0 veut dire "sans limite".
    pub const fn from_bytes_per_second(bytes: u64) -> Self {
        match NonZeroU64::new(bytes) {
            Some(limit) => Self::BytesPerSecond(limit),
            None => Self::Unlimited,
        }
    }

    /// Débit maximal, ou `None` sans limite.
    pub const fn bytes_per_second(self) -> Option<NonZeroU64> {
        match self {
            Self::Unlimited => None,
            Self::BytesPerSecond(limit) => Some(limit),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use super::{ConnectionCount, SpeedLimit};
    use crate::CoreError;

    #[test]
    fn connections_go_from_1_to_16_with_8_by_default() {
        let out = Err(CoreError::ConnectionCountOutOfRange { min: 1, max: 16 });
        assert_eq!(ConnectionCount::new(0), out);
        assert_eq!(ConnectionCount::new(1).map(ConnectionCount::get), Ok(1));
        assert_eq!(ConnectionCount::new(16).map(ConnectionCount::get), Ok(16));
        assert_eq!(ConnectionCount::new(17), out);
        assert_eq!(ConnectionCount::new(u8::MAX), out);
        assert_eq!(ConnectionCount::default().get(), 8);
        assert_eq!(ConnectionCount::try_from(256_u32), out);
        assert_eq!(
            ConnectionCount::try_from(12_u32).map(ConnectionCount::get),
            Ok(12)
        );
    }

    #[test]
    fn zero_means_no_speed_limit() {
        assert_eq!(SpeedLimit::from_bytes_per_second(0), SpeedLimit::Unlimited);
        assert_eq!(SpeedLimit::default(), SpeedLimit::Unlimited);
        assert_eq!(SpeedLimit::Unlimited.bytes_per_second(), None);
        let limited = SpeedLimit::from_bytes_per_second(512 * 1024);
        assert_eq!(limited.bytes_per_second(), NonZeroU64::new(512 * 1024));
    }
}
