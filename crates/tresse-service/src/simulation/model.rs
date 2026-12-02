//! Un téléchargement factice : segments, vitesses, phases et scénarios.
//!
//! Le pas de temps est de 100 ms (10 instantanés de progression par seconde au plus, comme le
//! contrat l'exige). Toute l'arithmétique est entière et saturante : aucune panique possible.

use tokio::time::{Duration, Instant};
use tresse_api::{
    DownloadKind, DownloadSnapshot, DownloadStatus, Failure, FailureKind, ProgressTick,
    SegmentSnapshot,
};

use crate::rng::Rng;

/// Pas de temps de la simulation.
pub(super) const TICK: Duration = Duration::from_millis(100);
/// Pas par seconde.
const TICKS_PER_SECOND: u64 = 10;
/// Taille minimale de chaque moitié lors d'un découpage dynamique.
const MIN_SPLIT: u64 = 2 * 1024 * 1024;
/// Au-delà, plus de découpage (la barre reste lisible et les messages petits).
const MAX_SEGMENTS: usize = 32;
/// Attente avant la nouvelle tentative qui suit une coupure simulée.
pub(super) const RETRY_DELAY: Duration = Duration::from_secs(5);
/// Durée de la connexion au serveur (en pas).
const CONNECT_TICKS: u8 = 4;
/// Durée de la fusion ou de la conversion d'une vidéo (en pas).
const FINISH_TICKS: u8 = 15;

/// Scénario choisi par des mots de l'adresse (`docs/06-contrat-backend-frontend.md`, section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Behavior {
    Normal,
    Slow,
    FailAt { percent: u64, kind: FailureKind },
    DropAt { percent: u64 },
}

impl Behavior {
    /// Mots reconnus (entiers, séparés par des caractères non alphanumériques) : `lent`,
    /// `coupure`, `expire`, `echec`, `introuvable`, `404`.
    pub(super) fn from_url(url: &str) -> Self {
        let lower = url.to_ascii_lowercase();
        let has = |word: &str| {
            lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|token| token == word)
        };
        if has("introuvable") || has("404") {
            Self::FailAt {
                percent: 0,
                kind: FailureKind::NotFound,
            }
        } else if has("expire") || has("echec") {
            Self::FailAt {
                percent: 35,
                kind: FailureKind::Forbidden,
            }
        } else if has("coupure") {
            Self::DropAt { percent: 40 }
        } else if has("lent") || has("slow") {
            Self::Slow
        } else {
            Self::Normal
        }
    }
}

/// Message français d'un échec simulé.
pub(super) fn failure_message(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::NotFound => {
            "Fichier introuvable sur le serveur (erreur 404). Vérifiez l'adresse."
        }
        FailureKind::Forbidden => {
            "Le serveur renvoie maintenant une page web au lieu du fichier : le lien a sans doute expiré."
        }
        FailureKind::Connection => {
            "La connexion au serveur a été coupée. Nouvelle tentative dans quelques secondes."
        }
        FailureKind::Timeout => "Le serveur ne répond plus.",
        FailureKind::Server => "Le serveur a rencontré une erreur.",
        FailureKind::Busy => "Le serveur est saturé pour le moment.",
        FailureKind::Disk => "Le disque est plein : libérez de la place puis reprenez.",
        FailureKind::Content => "Cette adresse mène à une page web, pas à un fichier.",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Connecting(u8),
    Transfer,
    Finishing(u8),
}

#[derive(Debug, Clone)]
struct SimSegment {
    start: u64,
    end: u64,
    downloaded: u64,
    connection: u16,
    speed: u64,
    planned: u64,
    released: bool,
}

impl SimSegment {
    fn len(&self) -> u64 {
        self.end.saturating_sub(self.start).saturating_add(1)
    }

    fn remaining(&self) -> u64 {
        self.len().saturating_sub(self.downloaded)
    }

    fn is_complete(&self) -> bool {
        self.remaining() == 0
    }
}

/// Changement à signaler à l'interface après un pas ou une action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Transition {
    Changed,
    Finished,
    Failed(Failure),
}

/// Paramètres d'un nouveau téléchargement factice.
#[derive(Debug, Clone)]
pub(super) struct Spec {
    pub snap: DownloadSnapshot,
    pub total: u64,
    pub connections: u16,
    pub base_speed: u64,
    pub behavior: Behavior,
    pub seed: u64,
}

/// Un téléchargement simulé.
#[derive(Debug, Clone)]
pub(super) struct SimDownload {
    pub snap: DownloadSnapshot,
    pub pending: bool,
    total: u64,
    segments: Vec<SimSegment>,
    media_done: u64,
    phase: Phase,
    behavior: Behavior,
    dropped: bool,
    retry_due: Option<Instant>,
    speed_smooth: u64,
    base_speed: u64,
    rng: Rng,
    audio_only: bool,
}

impl SimDownload {
    pub(super) fn new(spec: Spec) -> Self {
        let Spec {
            snap,
            total,
            connections,
            base_speed,
            behavior,
            seed,
        } = spec;
        let mut rng = Rng::new(seed);
        let segments = if snap.kind == DownloadKind::File && snap.resumable {
            initial_segments(total, connections, base_speed, &mut rng)
        } else if snap.kind == DownloadKind::File {
            initial_segments(total, 1, base_speed, &mut rng)
        } else {
            Vec::new()
        };
        let audio_only =
            snap.category == tresse_api::Category::Music && snap.kind == DownloadKind::Media;
        Self {
            snap,
            pending: false,
            total,
            segments,
            media_done: 0,
            phase: Phase::Idle,
            behavior,
            dropped: false,
            retry_due: None,
            speed_smooth: 0,
            base_speed,
            rng,
            audio_only,
        }
    }

    /// Place la progression initiale (scénario de démonstration) : un pourcentage par segment,
    /// ou un seul pour une vidéo.
    pub(super) fn with_progress(mut self, percents: &[u64]) -> Self {
        if self.segments.is_empty() {
            let percent = percents.first().copied().unwrap_or(0).min(100);
            self.media_done = self.total.saturating_mul(percent) / 100;
        } else {
            for (segment, percent) in self.segments.iter_mut().zip(percents) {
                segment.downloaded = segment.len().saturating_mul((*percent).min(100)) / 100;
            }
        }
        self.refresh_detail();
        self
    }

    /// Octets reçus.
    pub(super) fn downloaded(&self) -> u64 {
        if self.segments.is_empty() {
            self.media_done
        } else {
            self.segments
                .iter()
                .map(|s| s.downloaded)
                .fold(0u64, u64::saturating_add)
        }
    }

    fn percent(&self) -> u64 {
        self.downloaded()
            .saturating_mul(100)
            .checked_div(self.total)
            .unwrap_or(100)
    }

    /// Instantané complet, avec les valeurs calculées à jour.
    pub(super) fn snapshot(&self) -> DownloadSnapshot {
        let mut snap = self.snap.clone();
        snap.downloaded_bytes = self.downloaded();
        snap.total_bytes = Some(self.total);
        snap.segments = (!self.segments.is_empty()).then(|| self.segment_snapshots());
        let moving = matches!(self.phase, Phase::Transfer);
        snap.speed_bytes_per_second = moving.then_some(self.speed_smooth);
        snap.eta_seconds = if moving { self.eta() } else { None };
        snap
    }

    fn segment_snapshots(&self) -> Vec<SegmentSnapshot> {
        self.segments
            .iter()
            .map(|s| SegmentSnapshot {
                start: s.start,
                end: s.end,
                downloaded: s.downloaded,
                connection: s.connection,
            })
            .collect()
    }

    fn eta(&self) -> Option<u64> {
        (self.speed_smooth > 0)
            .then(|| self.total.saturating_sub(self.downloaded()) / self.speed_smooth)
    }

    /// Instantané de progression (événement `progress`).
    pub(super) fn tick_item(&self) -> ProgressTick {
        ProgressTick {
            id: self.snap.id.clone(),
            downloaded_bytes: self.downloaded(),
            speed_bytes_per_second: self.speed_smooth,
            eta_seconds: self.eta(),
            segments: (!self.segments.is_empty()).then(|| self.segment_snapshots()),
        }
    }

    /// Occupe une place de la file (hors captures en attente).
    pub(super) fn holds_a_slot(&self) -> bool {
        !self.pending
            && matches!(
                self.snap.status,
                DownloadStatus::Connecting | DownloadStatus::Downloading
            )
    }

    /// Reçoit des octets pendant ce pas.
    pub(super) fn is_transferring(&self) -> bool {
        self.phase == Phase::Transfer
    }

    /// Nouvelle tentative arrivée à échéance.
    pub(super) fn retry_is_due(&self, now: Instant) -> bool {
        self.snap.status == DownloadStatus::Retrying && self.retry_due.is_some_and(|due| due <= now)
    }

    fn set_status(&mut self, status: DownloadStatus) {
        if !self.pending {
            self.snap.status = status;
        }
    }

    /// Une place s'est libérée : connexion au serveur.
    pub(super) fn begin(&mut self) -> Transition {
        self.phase = Phase::Connecting(CONNECT_TICKS);
        self.set_status(DownloadStatus::Connecting);
        self.snap.status_detail = Some("Connexion au serveur...".to_owned());
        Transition::Changed
    }

    /// `startDownload` : de nouveau en file. `None` si l'état ne s'y prête pas (déjà actif).
    pub(super) fn restart(&mut self) -> Option<Transition> {
        match self.snap.status {
            DownloadStatus::Paused | DownloadStatus::Failed | DownloadStatus::Retrying => {
                self.snap.status = DownloadStatus::Queued;
                self.snap.failure = None;
                self.snap.retry_at = None;
                self.retry_due = None;
                self.phase = Phase::Idle;
                self.refresh_detail();
                Some(Transition::Changed)
            }
            _ => None,
        }
    }

    /// `pauseDownload`. `None` si l'état ne s'y prête pas.
    pub(super) fn pause(&mut self) -> Option<Transition> {
        match self.snap.status {
            DownloadStatus::Queued
            | DownloadStatus::Connecting
            | DownloadStatus::Downloading
            | DownloadStatus::Retrying => {
                self.snap.status = DownloadStatus::Paused;
                self.snap.retry_at = None;
                self.retry_due = None;
                self.phase = Phase::Idle;
                self.speed_smooth = 0;
                self.refresh_detail();
                Some(Transition::Changed)
            }
            _ => None,
        }
    }

    /// Statut public à la sortie de l'attente de confirmation.
    pub(super) fn confirm(&mut self) -> Vec<Transition> {
        self.pending = false;
        self.snap.status = match self.phase {
            Phase::Connecting(_) => DownloadStatus::Connecting,
            Phase::Transfer | Phase::Finishing(_) => DownloadStatus::Downloading,
            Phase::Idle if self.snap.completed_at.is_some() => DownloadStatus::Completed,
            Phase::Idle => DownloadStatus::Queued,
        };
        if self.snap.status == DownloadStatus::Completed {
            vec![Transition::Changed, Transition::Finished]
        } else {
            vec![Transition::Changed]
        }
    }

    /// Prépare le pas : octets voulus par chaque segment (vitesse propre +/- 15 %).
    pub(super) fn plan(&mut self) -> u64 {
        if self.phase != Phase::Transfer {
            return 0;
        }
        let slow = if self.behavior == Behavior::Slow {
            8
        } else {
            1
        };
        if self.segments.is_empty() {
            let jitter = self.rng.between(85, 115);
            let wanted = self.base_speed.saturating_mul(jitter) / 100 / TICKS_PER_SECOND / slow;
            return wanted
                .min(self.total.saturating_sub(self.media_done))
                .max(1);
        }
        let mut sum = 0u64;
        for segment in &mut self.segments {
            if segment.is_complete() {
                segment.planned = 0;
                continue;
            }
            let jitter = self.rng.between(85, 115);
            let wanted = segment.speed.saturating_mul(jitter) / 100 / TICKS_PER_SECOND / slow;
            segment.planned = wanted.min(segment.remaining()).max(1);
            sum = sum.saturating_add(segment.planned);
        }
        sum
    }

    /// Avance d'un pas. `granted` <= `planned` (limite de vitesse globale appliquée par l'appelant).
    pub(super) fn advance(
        &mut self,
        planned: u64,
        granted: u64,
        now: Instant,
        wall: jiff::Timestamp,
    ) -> Vec<Transition> {
        let mut out = Vec::new();
        match self.phase {
            Phase::Idle => return out,
            Phase::Connecting(left) => {
                if left > 1 {
                    self.phase = Phase::Connecting(left - 1);
                } else if let Behavior::FailAt { percent: 0, kind } = self.behavior {
                    out.extend(self.fail(kind));
                } else {
                    self.phase = Phase::Transfer;
                    self.set_status(DownloadStatus::Downloading);
                    self.refresh_detail();
                    out.push(Transition::Changed);
                }
                return out;
            }
            Phase::Finishing(left) => {
                if left > 1 {
                    self.phase = Phase::Finishing(left - 1);
                } else {
                    out.extend(self.complete(wall));
                }
                return out;
            }
            Phase::Transfer => {}
        }

        let before = self.percent();
        self.receive(planned, granted);
        let after = self.percent();

        if let Behavior::FailAt { percent, kind } = self.behavior
            && after >= percent
        {
            out.extend(self.fail(kind));
            return out;
        }
        if let Behavior::DropAt { percent } = self.behavior
            && !self.dropped
            && after >= percent
        {
            out.push(self.drop_connection(now, wall));
            return out;
        }
        if self.downloaded() >= self.total {
            if self.snap.kind == DownloadKind::Media {
                self.phase = Phase::Finishing(FINISH_TICKS);
                self.snap.status_detail = Some(if self.audio_only {
                    "Conversion de l'audio...".to_owned()
                } else {
                    "Fusion de la vidéo et de l'audio...".to_owned()
                });
                out.push(Transition::Changed);
            } else {
                out.extend(self.complete(wall));
            }
            return out;
        }
        if self.snap.kind == DownloadKind::Media && before < 60 && after >= 60 && !self.audio_only {
            self.refresh_detail();
            out.push(Transition::Changed);
        }
        out
    }

    fn receive(&mut self, planned: u64, granted: u64) {
        let scale = |wanted: u64| -> u64 {
            if planned == 0 {
                return 0;
            }
            let scaled =
                u128::from(wanted) * u128::from(granted.min(planned)) / u128::from(planned);
            u64::try_from(scaled).unwrap_or(wanted)
        };
        if self.segments.is_empty() {
            let got = scale(planned).min(self.total.saturating_sub(self.media_done));
            self.media_done = self.media_done.saturating_add(got);
        } else {
            for segment in &mut self.segments {
                let got = scale(segment.planned).min(segment.remaining());
                segment.downloaded = segment.downloaded.saturating_add(got);
            }
            self.split_for_free_connections();
        }
        let speed_now = granted.min(planned).saturating_mul(TICKS_PER_SECOND);
        self.speed_smooth = if self.speed_smooth == 0 {
            speed_now
        } else {
            self.speed_smooth
                .saturating_mul(3)
                .saturating_add(speed_now)
                / 4
        };
    }

    /// Découpage dynamique (ENG-06) : chaque connexion libérée prend la moitié du reste du segment
    /// le plus long, tant que chaque moitié dépasse `MIN_SPLIT`.
    fn split_for_free_connections(&mut self) {
        if !self.snap.resumable {
            return;
        }
        loop {
            if self.segments.len() >= MAX_SEGMENTS {
                return;
            }
            let Some(free) = self
                .segments
                .iter()
                .position(|s| s.is_complete() && !s.released)
            else {
                return;
            };
            let victim = self
                .segments
                .iter()
                .enumerate()
                .filter(|(_, s)| s.remaining() >= MIN_SPLIT.saturating_mul(2))
                .max_by_key(|(_, s)| s.remaining())
                .map(|(index, _)| index);
            let Some(victim) = victim else {
                // Rien d'assez gros à partager : la connexion reste libre.
                if let Some(segment) = self.segments.get_mut(free) {
                    segment.released = true;
                }
                return;
            };
            let (connection, speed) = match self.segments.get_mut(free) {
                Some(segment) => {
                    segment.released = true;
                    (segment.connection, segment.speed)
                }
                None => return,
            };
            let Some(old) = self.segments.get_mut(victim) else {
                return;
            };
            let middle = old
                .start
                .saturating_add(old.downloaded)
                .saturating_add(old.remaining() / 2);
            let new_segment = SimSegment {
                start: middle,
                end: old.end,
                downloaded: 0,
                connection,
                speed,
                planned: 0,
                released: false,
            };
            old.end = middle.saturating_sub(1);
            self.segments.insert(victim.saturating_add(1), new_segment);
        }
    }

    fn fail(&mut self, kind: FailureKind) -> Vec<Transition> {
        let failure = Failure {
            kind,
            message: failure_message(kind).to_owned(),
            server_detail: (kind == FailureKind::NotFound).then(|| "404 Not Found".to_owned()),
            attempts: self
                .snap
                .failure
                .as_ref()
                .map_or(1, |f| f.attempts.saturating_add(1)),
            kept_bytes: self.downloaded(),
        };
        self.phase = Phase::Idle;
        self.speed_smooth = 0;
        self.set_status(DownloadStatus::Failed);
        self.snap.status_detail = None;
        self.snap.failure = Some(failure.clone());
        vec![Transition::Changed, Transition::Failed(failure)]
    }

    fn drop_connection(&mut self, now: Instant, wall: jiff::Timestamp) -> Transition {
        self.dropped = true;
        self.phase = Phase::Idle;
        self.speed_smooth = 0;
        self.retry_due = Some(now + RETRY_DELAY);
        self.snap.retry_at = Some(stamp(wall.checked_add(RETRY_DELAY).unwrap_or(wall)));
        self.snap.failure = Some(Failure {
            kind: FailureKind::Connection,
            message: failure_message(FailureKind::Connection).to_owned(),
            server_detail: None,
            attempts: self
                .snap
                .failure
                .as_ref()
                .map_or(1, |f| f.attempts.saturating_add(1)),
            kept_bytes: self.downloaded(),
        });
        self.set_status(DownloadStatus::Retrying);
        self.snap.status_detail = None;
        Transition::Changed
    }

    fn complete(&mut self, wall: jiff::Timestamp) -> Vec<Transition> {
        self.phase = Phase::Idle;
        self.speed_smooth = 0;
        self.media_done = self.total;
        for segment in &mut self.segments {
            segment.downloaded = segment.len();
        }
        self.snap.status_detail = None;
        self.snap.failure = None;
        self.snap.completed_at = Some(stamp(wall));
        if self.pending {
            // Terminé avant la confirmation : la fenêtre de capture le montrera terminé.
            return vec![Transition::Changed];
        }
        self.snap.status = DownloadStatus::Completed;
        vec![Transition::Changed, Transition::Finished]
    }

    /// Étape affichée d'une vidéo selon l'avancement.
    fn refresh_detail(&mut self) {
        self.snap.status_detail = match (self.snap.kind, self.snap.status) {
            (
                DownloadKind::Media,
                DownloadStatus::Downloading | DownloadStatus::PendingConfirmation,
            ) => Some(if self.audio_only {
                "Audio".to_owned()
            } else if self.percent() >= 60 {
                "Audio (2/2)".to_owned()
            } else {
                "Vidéo (1/2)".to_owned()
            }),
            _ => None,
        };
    }

    /// Un échec simulé de démonstration (statut déjà échoué).
    pub(super) fn mark_failed(mut self, kind: FailureKind) -> Self {
        let _ = self.fail(kind);
        self
    }

    /// Une nouvelle tentative de démonstration, prévue dans `delay`.
    pub(super) fn mark_retrying(
        mut self,
        now: Instant,
        wall: jiff::Timestamp,
        delay: Duration,
    ) -> Self {
        self.retry_due = Some(now + delay);
        self.snap.retry_at = Some(stamp(wall.checked_add(delay).unwrap_or(wall)));
        self.snap.status = DownloadStatus::Retrying;
        self.snap.failure = Some(Failure {
            kind: FailureKind::Busy,
            message: "Le serveur est saturé (erreur 503). Nouvelle tentative prévue.".to_owned(),
            server_detail: Some("503 Service Unavailable".to_owned()),
            attempts: 2,
            kept_bytes: self.downloaded(),
        });
        self
    }

    /// Terminé (scénario de démonstration).
    pub(super) fn mark_completed(mut self, wall: jiff::Timestamp) -> Self {
        let _ = self.complete(wall);
        self
    }

    /// En cours de transfert (scénario de démonstration).
    pub(super) fn mark_transferring(mut self) -> Self {
        self.phase = Phase::Transfer;
        self.snap.status = DownloadStatus::Downloading;
        self.speed_smooth = self
            .base_speed
            .saturating_mul(u64::from(self.active_connections().max(1)));
        self.refresh_detail();
        self
    }

    fn active_connections(&self) -> u16 {
        u16::try_from(self.segments.iter().filter(|s| !s.is_complete()).count()).unwrap_or(u16::MAX)
    }

    /// En attente de confirmation : le transfert commence (ou non) avant la décision.
    pub(super) fn mark_pending(mut self, start_now: bool) -> Self {
        self.pending = true;
        self.snap.status = DownloadStatus::PendingConfirmation;
        if start_now {
            self.phase = Phase::Connecting(CONNECT_TICKS);
        }
        self
    }
}

fn initial_segments(
    total: u64,
    connections: u16,
    base_speed: u64,
    rng: &mut Rng,
) -> Vec<SimSegment> {
    let wanted = u64::from(connections.max(1));
    let count = (total / (1024 * 1024)).clamp(1, wanted);
    let chunk = total / count;
    (0..count)
        .map(|index| {
            let start = index.saturating_mul(chunk);
            let end = if index + 1 == count {
                total.saturating_sub(1)
            } else {
                start.saturating_add(chunk).saturating_sub(1)
            };
            SimSegment {
                start,
                end,
                downloaded: 0,
                connection: u16::try_from(index + 1).unwrap_or(u16::MAX),
                speed: base_speed.saturating_mul(rng.between(60, 140)) / 100,
                planned: 0,
                released: false,
            }
        })
        .collect()
}

/// Date RFC 3339 à la seconde, en UTC.
pub(super) fn stamp(at: jiff::Timestamp) -> String {
    jiff::Timestamp::from_second(at.as_second())
        .unwrap_or(at)
        .to_string()
}
