//! Quantités d'octets et plages d'octets.

use crate::CoreError;

/// Nombre d'octets ; additions et soustractions vérifiées (jamais de débordement silencieux).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ByteCount(u64);

impl ByteCount {
    /// Zéro octet.
    pub const ZERO: Self = Self(0);

    /// Enveloppe un nombre d'octets.
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// Valeur brute.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Somme, ou `None` si elle déborde.
    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(sum) => Some(Self(sum)),
            None => None,
        }
    }

    /// Différence, ou `None` si elle serait négative.
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(difference) => Some(Self(difference)),
            None => None,
        }
    }
}

impl From<u64> for ByteCount {
    fn from(bytes: u64) -> Self {
        Self(bytes)
    }
}

/// Plage d'octets `[start, end_inclusive]` d'un fichier, comme dans un en-tête HTTP `Range`.
///
/// Invariants : `start <= end_inclusive < u64::MAX` (la taille tient donc toujours dans un `u64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteRange {
    start: u64,
    end_inclusive: u64,
}

impl ByteRange {
    /// Valide une plage.
    pub const fn new(start: u64, end_inclusive: u64) -> Result<Self, CoreError> {
        if start > end_inclusive || end_inclusive == u64::MAX {
            Err(CoreError::InvalidByteRange)
        } else {
            Ok(Self {
                start,
                end_inclusive,
            })
        }
    }

    /// Premier octet.
    pub const fn start(self) -> u64 {
        self.start
    }

    /// Dernier octet (compris).
    pub const fn end_inclusive(self) -> u64 {
        self.end_inclusive
    }

    /// Nombre d'octets de la plage (au moins 1). Ni la soustraction ni l'ajout de 1 ne peuvent
    /// déborder, d'après les invariants.
    pub const fn byte_count(self) -> ByteCount {
        ByteCount(self.end_inclusive - self.start + 1)
    }

    /// Vrai si `offset` est dans la plage.
    pub const fn contains(self, offset: u64) -> bool {
        self.start <= offset && offset <= self.end_inclusive
    }
}

#[cfg(test)]
mod tests {
    use super::{ByteCount, ByteRange};
    use crate::CoreError;

    #[test]
    fn a_byte_count_converts_from_its_number() {
        assert_eq!(ByteCount::from(4096).get(), 4096);
    }

    #[test]
    fn byte_counts_refuse_to_overflow_or_go_negative() {
        let max = ByteCount::new(u64::MAX);
        assert_eq!(max.checked_add(ByteCount::new(1)), None);
        assert_eq!(
            ByteCount::new(2).checked_add(ByteCount::new(3)),
            Some(ByteCount::new(5))
        );
        assert_eq!(ByteCount::ZERO.checked_sub(ByteCount::new(1)), None);
        assert_eq!(
            ByteCount::new(5).checked_sub(ByteCount::new(5)),
            Some(ByteCount::ZERO)
        );
        assert_eq!(ByteCount::default(), ByteCount::ZERO);
    }

    #[test]
    fn ranges_keep_start_before_end_and_stop_before_the_last_value() {
        assert_eq!(ByteRange::new(5, 4), Err(CoreError::InvalidByteRange));
        assert_eq!(
            ByteRange::new(0, u64::MAX),
            Err(CoreError::InvalidByteRange)
        );
        let one = ByteRange::new(0, 0).unwrap();
        assert_eq!(one.byte_count(), ByteCount::new(1));
        let widest = ByteRange::new(0, u64::MAX - 1).unwrap();
        assert_eq!(widest.byte_count(), ByteCount::new(u64::MAX));
    }

    #[test]
    fn ranges_know_their_size_and_bounds() {
        let range = ByteRange::new(10, 19).unwrap();
        assert_eq!(range.byte_count(), ByteCount::new(10));
        assert!(!range.contains(9));
        assert!(range.contains(10));
        assert!(range.contains(19));
        assert!(!range.contains(20));
        assert_eq!((range.start(), range.end_inclusive()), (10, 19));
    }
}
