//! Machine à états d'un téléchargement (`docs/03-methodologie.md`, 3.5).
//!
//! Toute transition absente de la table est refusée par [`CoreError::InvalidTransition`] : c'est un
//! bogue de l'appelant, jamais un état atteint en silence.

use crate::{CoreError, ErrorKind};

/// Moment d'une nouvelle tentative, en millisecondes depuis l'époque Unix (UTC). Le domaine ne lit
/// pas l'horloge : le service fournit la valeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RetryAt(u64);

impl RetryAt {
    /// Depuis des millisecondes Unix.
    pub const fn from_unix_millis(millis: u64) -> Self {
        Self(millis)
    }

    /// Millisecondes Unix.
    pub const fn unix_millis(self) -> u64 {
        self.0
    }
}

/// État d'un téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DownloadState {
    /// La fenêtre de capture attend la décision ; le transfert tourne peut-être déjà.
    PendingConfirmation,
    /// En attente d'une place libre.
    Queued,
    /// Interrogation du serveur (sonde).
    Connecting,
    /// Transfert en cours.
    Downloading,
    /// Nouvelle tentative planifiée.
    Retrying(RetryAt),
    /// Arrêté ; reprise possible.
    Paused,
    /// Échec définitif ou tentatives épuisées.
    Failed(ErrorKind),
    /// Terminé, fichier à sa place.
    Completed,
    /// Capture annulée avant confirmation (fichiers partiels effacés, REL-09) : état final.
    Removed,
}

/// Événement qui fait changer d'état.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DownloadEvent {
    /// L'utilisateur garde le téléchargement capturé : il prend l'état de son transfert.
    Confirm(TransferState),
    /// L'utilisateur annule une capture.
    Cancel,
    /// Une place s'est libérée dans la file.
    SlotFree,
    /// La sonde a répondu : le transfert commence.
    ProbeSucceeded,
    /// Erreur passagère, tentatives restantes : nouvelle tentative à l'heure donnée.
    RetryLater(RetryAt),
    /// Erreur définitive, ou tentatives épuisées.
    GiveUp(ErrorKind),
    /// L'heure de la nouvelle tentative est arrivée.
    RetryTimeReached,
    /// Tous les segments sont complets et le renommage final a réussi.
    Finished,
    /// Mise en pause (annule une nouvelle tentative planifiée, REL-07).
    Pause,
    /// Démarrage ou reprise.
    Start,
}

/// État du transfert d'un téléchargement capturé, au moment où il est confirmé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransferState {
    /// Pas encore commencé.
    Queued,
    /// Sonde en cours.
    Connecting,
    /// Transfert en cours.
    Downloading,
    /// Nouvelle tentative planifiée.
    Retrying(RetryAt),
    /// Échec.
    Failed(ErrorKind),
    /// Déjà terminé.
    Completed,
}

impl From<TransferState> for DownloadState {
    fn from(transfer: TransferState) -> Self {
        match transfer {
            TransferState::Queued => Self::Queued,
            TransferState::Connecting => Self::Connecting,
            TransferState::Downloading => Self::Downloading,
            TransferState::Retrying(at) => Self::Retrying(at),
            TransferState::Failed(kind) => Self::Failed(kind),
            TransferState::Completed => Self::Completed,
        }
    }
}

impl DownloadState {
    /// Applique un événement ; refuse toute transition absente de la table 3.5.
    pub fn apply(self, event: DownloadEvent) -> Result<Self, CoreError> {
        use DownloadEvent as E;
        use DownloadState as S;
        let next = match (self, event) {
            (S::PendingConfirmation, E::Confirm(transfer)) => transfer.into(),
            (S::PendingConfirmation, E::Cancel) => S::Removed,
            (S::Queued, E::SlotFree) => S::Connecting,
            (S::Connecting, E::ProbeSucceeded) => S::Downloading,
            (S::Connecting | S::Downloading, E::RetryLater(at)) => S::Retrying(at),
            (S::Connecting | S::Downloading, E::GiveUp(kind)) => S::Failed(kind),
            // Heure de reprise atteinte, ou démarrage depuis la pause, l'échec ou l'attente.
            (S::Retrying(_), E::RetryTimeReached)
            | (S::Paused | S::Failed(_) | S::Retrying(_), E::Start) => S::Queued,
            (S::Downloading, E::Finished) => S::Completed,
            (S::Queued | S::Connecting | S::Downloading | S::Retrying(_), E::Pause) => S::Paused,
            _ => {
                return Err(CoreError::InvalidTransition {
                    from: self.name(),
                    event: event.name(),
                });
            }
        };
        Ok(next)
    }

    /// État à reprendre au redémarrage de l'application : rien ne repart tout seul, un transfert
    /// interrompu devient `Paused` ; les autres états sont gardés.
    #[must_use]
    pub const fn after_restart(self) -> Self {
        match self {
            Self::Queued | Self::Connecting | Self::Downloading | Self::Retrying(_) => Self::Paused,
            other => other,
        }
    }

    /// Vrai si plus aucun événement ne peut changer cet état.
    pub const fn is_final(self) -> bool {
        matches!(self, Self::Completed | Self::Removed)
    }

    /// Nom stable, pour les journaux.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PendingConfirmation => "PendingConfirmation",
            Self::Queued => "Queued",
            Self::Connecting => "Connecting",
            Self::Downloading => "Downloading",
            Self::Retrying(_) => "Retrying",
            Self::Paused => "Paused",
            Self::Failed(_) => "Failed",
            Self::Completed => "Completed",
            Self::Removed => "Removed",
        }
    }
}

impl DownloadEvent {
    /// Nom stable, pour les journaux.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Confirm(_) => "Confirm",
            Self::Cancel => "Cancel",
            Self::SlotFree => "SlotFree",
            Self::ProbeSucceeded => "ProbeSucceeded",
            Self::RetryLater(_) => "RetryLater",
            Self::GiveUp(_) => "GiveUp",
            Self::RetryTimeReached => "RetryTimeReached",
            Self::Finished => "Finished",
            Self::Pause => "Pause",
            Self::Start => "Start",
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{DownloadEvent as E, DownloadState as S, RetryAt, TransferState as T};
    use crate::{CoreError, ErrorKind};

    const AT: RetryAt = RetryAt::from_unix_millis(1_764_510_000_000);

    fn states() -> Vec<S> {
        vec![
            S::PendingConfirmation,
            S::Queued,
            S::Connecting,
            S::Downloading,
            S::Retrying(AT),
            S::Paused,
            S::Failed(ErrorKind::Server),
            S::Completed,
            S::Removed,
        ]
    }

    fn events() -> Vec<E> {
        vec![
            E::Confirm(T::Downloading),
            E::Cancel,
            E::SlotFree,
            E::ProbeSucceeded,
            E::RetryLater(AT),
            E::GiveUp(ErrorKind::NotFound),
            E::RetryTimeReached,
            E::Finished,
            E::Pause,
            E::Start,
        ]
    }

    /// La table 3.5, ligne par ligne.
    fn table() -> Vec<(S, E, S)> {
        let mut rows = vec![
            (
                S::PendingConfirmation,
                E::Confirm(T::Downloading),
                S::Downloading,
            ),
            (S::PendingConfirmation, E::Cancel, S::Removed),
            (S::Queued, E::SlotFree, S::Connecting),
            (S::Connecting, E::ProbeSucceeded, S::Downloading),
            (S::Connecting, E::RetryLater(AT), S::Retrying(AT)),
            (S::Downloading, E::RetryLater(AT), S::Retrying(AT)),
            (
                S::Connecting,
                E::GiveUp(ErrorKind::NotFound),
                S::Failed(ErrorKind::NotFound),
            ),
            (
                S::Downloading,
                E::GiveUp(ErrorKind::NotFound),
                S::Failed(ErrorKind::NotFound),
            ),
            (S::Retrying(AT), E::RetryTimeReached, S::Queued),
            (S::Downloading, E::Finished, S::Completed),
            (S::Paused, E::Start, S::Queued),
            (S::Failed(ErrorKind::Server), E::Start, S::Queued),
            (S::Retrying(AT), E::Start, S::Queued),
        ];
        for from in [S::Queued, S::Connecting, S::Downloading, S::Retrying(AT)] {
            rows.push((from, E::Pause, S::Paused));
        }
        rows
    }

    #[test]
    fn names_retry_times_and_final_states_are_stable() {
        assert_eq!(RetryAt::from_unix_millis(1_234).unix_millis(), 1_234);
        for state in states() {
            assert_eq!(format!("{state:?}").split('(').next(), Some(state.name()));
            assert_eq!(
                state.is_final(),
                matches!(state, S::Completed | S::Removed),
                "{state:?}"
            );
        }
        for event in events() {
            assert_eq!(format!("{event:?}").split('(').next(), Some(event.name()));
        }
    }

    #[test]
    fn every_line_of_the_table_is_allowed() {
        for (from, event, to) in table() {
            assert_eq!(from.apply(event), Ok(to), "{from:?} + {event:?}");
        }
    }

    #[test]
    fn every_other_combination_is_refused_with_its_names() {
        let allowed = table();
        for from in states() {
            for event in events() {
                if allowed.iter().any(|(f, e, _)| *f == from && *e == event) {
                    continue;
                }
                assert_eq!(
                    from.apply(event),
                    Err(CoreError::InvalidTransition {
                        from: from.name(),
                        event: event.name()
                    }),
                    "{from:?} + {event:?}"
                );
            }
        }
    }

    #[test]
    fn a_confirmed_capture_takes_the_state_of_its_transfer() {
        for (transfer, expected) in [
            (T::Queued, S::Queued),
            (T::Connecting, S::Connecting),
            (T::Downloading, S::Downloading),
            (T::Retrying(AT), S::Retrying(AT)),
            (T::Failed(ErrorKind::Disk), S::Failed(ErrorKind::Disk)),
            (T::Completed, S::Completed),
        ] {
            assert_eq!(
                S::PendingConfirmation.apply(E::Confirm(transfer)),
                Ok(expected)
            );
        }
    }

    #[test]
    fn rel_07_pausing_cancels_the_planned_retry() {
        assert_eq!(S::Retrying(AT).apply(E::Pause), Ok(S::Paused));
        // Plus d'heure de reprise après la pause : l'événement d'horloge est refusé.
        assert!(S::Paused.apply(E::RetryTimeReached).is_err());
    }

    #[test]
    fn interrupted_transfers_come_back_paused_after_a_restart() {
        for state in [S::Queued, S::Connecting, S::Downloading, S::Retrying(AT)] {
            assert_eq!(state.after_restart(), S::Paused);
        }
        for state in [
            S::PendingConfirmation,
            S::Paused,
            S::Failed(ErrorKind::Busy),
            S::Completed,
            S::Removed,
        ] {
            assert_eq!(state.after_restart(), state);
        }
    }

    fn any_event() -> impl Strategy<Value = E> {
        prop::sample::select(vec![
            E::Confirm(T::Queued),
            E::Confirm(T::Downloading),
            E::Confirm(T::Completed),
            E::Cancel,
            E::SlotFree,
            E::ProbeSucceeded,
            E::RetryLater(AT),
            E::GiveUp(ErrorKind::Timeout),
            E::RetryTimeReached,
            E::Finished,
            E::Pause,
            E::Start,
        ])
    }

    proptest! {
        #[test]
        fn random_event_sequences_only_follow_the_table(events in prop::collection::vec(any_event(), 0..200)) {
            let mut state = S::PendingConfirmation;
            for event in events {
                match state.apply(event) {
                    Ok(next) => {
                        prop_assert!(!state.is_final(), "sortie d'un état final : {:?}", state);
                        // Terminé seulement depuis Téléchargement ou par confirmation d'un transfert fini.
                        if next == S::Completed {
                            prop_assert!(
                                state == S::Downloading
                                    || (state == S::PendingConfirmation && event == E::Confirm(T::Completed))
                            );
                        }
                        state = next;
                    }
                    Err(CoreError::InvalidTransition { .. }) => {}
                    Err(other) => prop_assert!(false, "erreur inattendue {:?}", other),
                }
                prop_assert!(!(state.after_restart() == S::Downloading));
            }
        }
    }
}
