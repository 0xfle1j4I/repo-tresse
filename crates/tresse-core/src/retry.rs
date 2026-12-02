//! Nouvelles tentatives d'un téléchargement interrompu (ERR-03, ERR-04).

use std::num::NonZeroU32;
use std::time::Duration;

use crate::{CoreError, ErrorKind};

/// Politique de reprise d'un téléchargement entier interrompu.
///
/// Attente avant la tentative suivante : 5 s, puis le double à chaque échec, plafonnée à une minute
/// (5, 10, 20, 40, 60, 60...). On abandonne après un nombre d'échecs consécutifs SANS progrès
/// (20 par défaut) : un téléchargement qui avance n'est jamais abandonné pour ses coupures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    max_attempts_without_progress: NonZeroU32,
}

/// Décision après un échec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDecision {
    /// Réessayer après cette attente.
    RetryAfter(Duration),
    /// Abandonner : l'échec est montré à l'utilisateur.
    GiveUp,
}

impl RetryPolicy {
    /// Première attente.
    pub const BASE_DELAY: Duration = Duration::from_secs(5);
    /// Attente maximale.
    pub const MAX_DELAY: Duration = Duration::from_mins(1);
    /// Échecs consécutifs sans progrès tolérés par défaut.
    pub const DEFAULT_MAX_ATTEMPTS: u32 = 20;
    /// Plafond accepté pour le réglage (au-delà, un téléchargement bloqué tournerait des heures).
    pub const MAX_MAX_ATTEMPTS: u32 = 100;

    /// Politique avec un nombre maximal d'échecs consécutifs sans progrès (1 à 100).
    pub fn new(max_attempts_without_progress: u32) -> Result<Self, CoreError> {
        NonZeroU32::new(max_attempts_without_progress)
            .filter(|max| max.get() <= Self::MAX_MAX_ATTEMPTS)
            .map(|max| Self {
                max_attempts_without_progress: max,
            })
            .ok_or(CoreError::RetryAttemptsOutOfRange {
                max: Self::MAX_MAX_ATTEMPTS,
            })
    }

    /// Échecs consécutifs sans progrès tolérés.
    pub const fn max_attempts_without_progress(self) -> u32 {
        self.max_attempts_without_progress.get()
    }

    /// Attente avant de réessayer après le `attempt`-ième échec consécutif (1 pour le premier).
    pub fn delay(attempt: NonZeroU32) -> Duration {
        let doublings = attempt.get().saturating_sub(1).min(10);
        Self::BASE_DELAY
            .saturating_mul(1 << doublings)
            .min(Self::MAX_DELAY)
    }

    /// Décide après un échec, `attempt` étant le nombre d'échecs consécutifs sans progrès, celui-ci
    /// compris. Seules les erreurs passagères sont réessayées (ERR-03) ; un accès refusé a droit à une
    /// seule seconde chance, car certains serveurs refusent ainsi une connexion de trop.
    pub fn decide(self, kind: ErrorKind, attempt: NonZeroU32) -> RetryDecision {
        let allowed = if kind.is_transient() {
            attempt <= self.max_attempts_without_progress
        } else {
            kind == ErrorKind::Forbidden && attempt.get() == 1
        };
        if allowed {
            RetryDecision::RetryAfter(Self::delay(attempt))
        } else {
            RetryDecision::GiveUp
        }
    }
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts_without_progress: NonZeroU32::new(Self::DEFAULT_MAX_ATTEMPTS)
                .unwrap_or(NonZeroU32::MIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;
    use std::time::Duration;

    use super::{RetryDecision, RetryPolicy};
    use crate::{CoreError, ErrorKind};

    fn nth(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }

    #[test]
    fn err_03_retries_passing_errors_only() {
        let policy = RetryPolicy::default();
        for kind in [
            ErrorKind::Connection,
            ErrorKind::Timeout,
            ErrorKind::Server,
            ErrorKind::Busy,
        ] {
            assert_eq!(
                policy.decide(kind, nth(1)),
                RetryDecision::RetryAfter(Duration::from_secs(5))
            );
            assert!(matches!(
                policy.decide(kind, nth(20)),
                RetryDecision::RetryAfter(_)
            ));
            assert_eq!(policy.decide(kind, nth(21)), RetryDecision::GiveUp);
        }
        for kind in [
            ErrorKind::NotFound,
            ErrorKind::Disk,
            ErrorKind::Content,
            ErrorKind::Media,
            ErrorKind::Cancelled,
        ] {
            assert_eq!(
                policy.decide(kind, nth(1)),
                RetryDecision::GiveUp,
                "{kind:?}"
            );
        }
        // Accès refusé : une seule seconde chance (serveur qui limite les connexions).
        assert!(matches!(
            policy.decide(ErrorKind::Forbidden, nth(1)),
            RetryDecision::RetryAfter(_)
        ));
        assert_eq!(
            policy.decide(ErrorKind::Forbidden, nth(2)),
            RetryDecision::GiveUp
        );
    }

    #[test]
    fn err_04_waits_longer_after_each_failure_up_to_a_minute() {
        let delays: Vec<u64> = (1..=8)
            .map(|n| RetryPolicy::delay(nth(n)).as_secs())
            .collect();
        assert_eq!(delays, [5, 10, 20, 40, 60, 60, 60, 60]);
        assert_eq!(RetryPolicy::delay(nth(u32::MAX)), Duration::from_mins(1));
    }

    #[test]
    fn the_attempt_limit_goes_from_1_to_100() {
        let out = Err(CoreError::RetryAttemptsOutOfRange { max: 100 });
        assert_eq!(RetryPolicy::new(0), out);
        assert_eq!(RetryPolicy::new(101), out);
        let one = RetryPolicy::new(1).unwrap();
        assert_eq!(one.max_attempts_without_progress(), 1);
        assert_eq!(one.decide(ErrorKind::Busy, nth(2)), RetryDecision::GiveUp);
        assert_eq!(RetryPolicy::default().max_attempts_without_progress(), 20);
    }
}
