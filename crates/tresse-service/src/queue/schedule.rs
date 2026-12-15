//! Départ programmé de la file (NEW-28) : à l'heure choisie, tout ce qui est en pause ou en échec
//! repart, comme "Tout reprendre". L'heure est gardée dans `meta` (pas dans les réglages : une
//! fenêtre Réglages ouverte la réécrirait périmée) ; une heure passée pendant que Tresse était fermé
//! est oubliée au démarrage, sans rien lancer.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use tokio::time::Instant;
use tresse_api::{self as api, ApiError, BackendEvent};

use super::{Queue, runner::Runner};

/// Clé de `meta` ; une valeur vide = aucune programmation.
pub(super) const META_KEY: &str = "scheduledStart";
/// Programmation acceptée au plus une semaine à l'avance.
const MAX_AHEAD: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Réveil au moins une fois par minute : l'horloge monotone de Tokio s'arrête pendant la mise en
/// veille, l'heure murale est relue à chaque réveil.
const CHECK_EVERY: Duration = Duration::from_secs(60);

/// Heure demandée (RFC 3339), à venir et à moins d'une semaine.
pub(super) fn parse(text: &str, now: Timestamp) -> Result<Timestamp, ApiError> {
    let at: Timestamp = text
        .trim()
        .parse()
        .map_err(|_| ApiError::invalid("at", "Heure illisible."))?;
    if at <= now {
        return Err(ApiError::invalid("at", "Choisissez une heure à venir."));
    }
    if now.duration_until(at) > MAX_AHEAD {
        return Err(ApiError::invalid(
            "at",
            "Programmez au plus une semaine à l'avance.",
        ));
    }
    Ok(at)
}

/// Prochain réveil de l'acteur : l'heure programmée, ou dans une minute au plus.
pub(super) fn wake_at(at: Timestamp, now: Timestamp) -> Instant {
    let left = Duration::try_from(now.duration_until(at)).unwrap_or(Duration::ZERO);
    Instant::now() + left.min(CHECK_EVERY)
}

/// Heure relue au démarrage : `None` si absente, illisible ou déjà passée.
pub(super) fn restored(text: Option<&str>, now: Timestamp) -> Option<Timestamp> {
    let at: Timestamp = text?.parse().ok()?;
    if at > now {
        Some(at)
    } else {
        tracing::info!("départ programmé manqué pendant que Tresse était fermé : oublié");
        None
    }
}

fn schedule_to_api(at: Option<Timestamp>) -> api::Schedule {
    api::Schedule {
        at: at.map(|at| at.to_string()),
    }
}

impl<R: Runner> Queue<R> {
    /// Relit la programmation enregistrée (premier tour de l'acteur).
    pub(super) async fn load_schedule(&mut self) {
        let stored = self.handle.meta(META_KEY).await.ok().flatten();
        self.scheduled = restored(stored.as_deref(), Timestamp::now());
        if self.scheduled.is_none() && stored.is_some_and(|text| !text.is_empty()) {
            let _ = self.handle.set_meta(META_KEY, "").await;
        }
    }

    pub(super) fn schedule(&self) -> api::Schedule {
        schedule_to_api(self.scheduled)
    }

    /// `setSchedule` : programme (heure RFC 3339) ou annule (`at` absent).
    pub(super) async fn set_schedule(
        &mut self,
        request: &api::ScheduleRequest,
    ) -> Result<api::Schedule, ApiError> {
        let at = request
            .at
            .as_deref()
            .map(|text| parse(text, Timestamp::now()))
            .transpose()?;
        self.store_schedule(at).await?;
        Ok(self.schedule())
    }

    async fn store_schedule(&mut self, at: Option<Timestamp>) -> Result<(), ApiError> {
        let text = at.map(|at| at.to_string()).unwrap_or_default();
        self.handle
            .set_meta(META_KEY, &text)
            .await
            .map_err(|error| super::store_failed(&error))?;
        self.scheduled = at;
        self.emit(BackendEvent::ScheduleChanged {
            at: at.map(|at| at.to_string()),
        });
        Ok(())
    }

    /// Réveil : l'heure est-elle venue ? Alors tout repart et la programmation s'efface.
    pub(super) async fn on_schedule_due(&mut self) {
        let Some(at) = self.scheduled else {
            return;
        };
        if Timestamp::now() < at {
            return;
        }
        let affected = self.start_all().await.affected;
        tracing::info!(affected, "départ programmé : file relancée");
        if self.store_schedule(None).await.is_err() {
            // Base indisponible : oubliée en mémoire, pour ne pas relancer en boucle.
            self.scheduled = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};

    use super::{parse, restored};

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn new_28_a_start_time_must_be_ahead_and_within_a_week() {
        let now = at("2026-12-14T21:00:00Z");
        assert_eq!(
            parse("2026-12-15T02:00:00+01:00", now).unwrap(),
            at("2026-12-15T01:00:00Z")
        );
        for refused in [
            "2026-12-14T21:00:00Z",
            "2026-12-14T20:59:00Z",
            "2026-12-21T21:00:01Z",
            "demain",
            "",
        ] {
            assert!(parse(refused, now).is_err(), "{refused}");
        }
        let week = now + SignedDuration::from_hours(7 * 24);
        assert!(parse(&week.to_string(), now).is_ok());
    }

    #[test]
    fn a_start_time_missed_while_closed_is_forgotten() {
        let now = at("2026-12-14T21:00:00Z");
        assert_eq!(
            restored(Some("2026-12-14T22:00:00Z"), now),
            Some(at("2026-12-14T22:00:00Z"))
        );
        assert_eq!(restored(Some("2026-12-14T20:00:00Z"), now), None);
        assert_eq!(restored(Some(""), now), None);
        assert_eq!(restored(Some("pas une date"), now), None);
        assert_eq!(restored(None, now), None);
    }
}
