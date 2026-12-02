//! Un téléchargement de la file : son enregistrement durable et son état en mémoire.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tresse_api as api;
use tresse_core::{
    DownloadKind, DownloadState, FileName, HttpUrl, RangeSupport, SaveDir, Settings,
};
use tresse_engine::{Job, RequestContext, Resume};
use tresse_store::StoredDownload;

use super::convert::{category_to_api, failure_kind_to_api, id_to_api, stamp};
use super::media::{INSTALLING, MediaJob};
use crate::rules::parse_http_url;

/// Fenêtre de la mesure de vitesse.
const SPEED_WINDOW: Duration = Duration::from_secs(3);

/// Transfert lancé ; gardé jusqu'à la fin de sa tâche, même après une demande d'arrêt : deux
/// transferts du même téléchargement n'écrivent jamais en même temps dans le même fichier.
#[derive(Debug)]
pub(super) struct Running {
    /// Arrête le transfert.
    pub cancel: CancellationToken,
    /// Arrêt demandé (pause, retrait, arrêt du service) : la fin du transfert n'est pas un échec.
    pub stopping: bool,
}

impl Running {
    pub(super) fn stop(&mut self) {
        self.stopping = true;
        self.cancel.cancel();
    }
}

/// Vitesse moyenne sur les dernières secondes, d'après la progression en direct.
#[derive(Debug, Default)]
pub(super) struct Meter {
    samples: VecDeque<(Instant, u64)>,
}

impl Meter {
    pub(super) fn record(&mut self, now: Instant, received: u64) {
        if self
            .samples
            .back()
            .is_some_and(|&(_, last)| received < last)
        {
            // Reprise depuis le début : l'ancienne mesure ne veut plus rien dire.
            self.samples.clear();
        }
        self.samples.push_back((now, received));
        while self.samples.len() > 2
            && self
                .samples
                .front()
                .is_some_and(|&(at, _)| now.duration_since(at) > SPEED_WINDOW)
        {
            self.samples.pop_front();
        }
    }

    /// Octets par seconde.
    pub(super) fn speed(&self) -> u64 {
        match (self.samples.front(), self.samples.back()) {
            (Some(&(first_at, first)), Some(&(last_at, last))) if last_at > first_at => {
                let millis = last_at.duration_since(first_at).as_millis().max(1);
                let bytes = u128::from(last.saturating_sub(first));
                u64::try_from(bytes * 1000 / millis).unwrap_or(u64::MAX)
            }
            _ => 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.samples.clear();
    }
}

/// Contexte du navigateur qui a confié le fichier : en mémoire seulement (NEW-01), perdu au
/// redémarrage (le téléchargement repart alors sans les cookies).
#[derive(Clone, Default)]
pub(super) struct Browser {
    pub cookie: Option<String>,
    pub user_agent: Option<String>,
}

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Browser")
            .field("cookie", &self.cookie.as_ref().map(|_| "(masqué)"))
            .field("user_agent", &self.user_agent)
            .finish()
    }
}

/// Un téléchargement de la file.
#[derive(Debug)]
pub(super) struct Entry {
    /// Enregistrement durable ; pour une capture en attente, `state` est l'état de son transfert.
    pub record: StoredDownload,
    /// Capture en attente de confirmation : hors de la liste et sans événement (REL-08).
    pub pending: bool,
    /// Transfert lancé.
    pub running: Option<Running>,
    /// Échéance de la nouvelle tentative (`Retrying`).
    pub retry_due: Option<Instant>,
    /// Octets reçus en direct (affichage).
    pub live: u64,
    /// Taille annoncée par la sonde, avant le premier plan.
    pub size_hint: Option<u64>,
    /// Nom que le moteur donne au fichier : un autre nom demandé en route est appliqué à la fin.
    pub engine_name: Option<FileName>,
    /// Vitesse.
    pub meter: Meter,
    /// Fichier terminé en cours de déplacement vers sa destination.
    pub moving: bool,
    /// Contexte du navigateur (cookies, agent), jamais enregistré.
    pub browser: Browser,
    /// Vidéo en attente de l'installation des outils.
    pub awaiting_tools: bool,
    /// Vidéo : étape en clair (fusion, conversion...).
    pub media_phase: Option<String>,
    /// Vidéo : titre donné par yt-dlp (affiché tant que le fichier n'a pas de nom).
    pub media_title: Option<String>,
    /// Vidéo : dernier enregistrement de la progression.
    pub last_saved: Option<Instant>,
    /// Adresse atteinte après redirections (sonde), si elle diffère : en mémoire seulement, jamais
    /// montrée ni journalisée (elle peut porter des jetons) ; sert aux avertissements T17 et T31.
    pub final_url: Option<HttpUrl>,
}

impl Entry {
    pub(super) fn new(record: StoredDownload) -> Self {
        Self {
            record,
            pending: false,
            running: None,
            retry_due: None,
            live: 0,
            size_hint: None,
            engine_name: None,
            meter: Meter::default(),
            moving: false,
            browser: Browser::default(),
            awaiting_tools: false,
            media_phase: None,
            media_title: None,
            last_saved: None,
            final_url: None,
        }
    }

    /// Forme enregistrée : une capture en attente l'est comme telle.
    pub(super) fn stored(&self) -> StoredDownload {
        let mut record = self.record.clone();
        if self.pending {
            record.state = DownloadState::PendingConfirmation;
        }
        record
    }

    /// Octets synchronisés sur le disque.
    pub(super) fn durable(&self) -> u64 {
        self.record
            .plan
            .as_ref()
            .map_or(self.record.downloaded_without_plan.get(), |plan| {
                plan.downloaded().get()
            })
    }

    /// Octets reçus, en direct pendant le transfert.
    pub(super) fn received(&self) -> u64 {
        if self.running.is_some() {
            self.durable().max(self.live)
        } else {
            self.durable()
        }
    }

    fn total(&self) -> Option<u64> {
        self.record
            .plan
            .as_ref()
            .map(|plan| plan.total().get())
            .or(self.size_hint)
            // Terminé sans plan (serveur sans plages) : la taille est ce qui a été reçu, même après
            // un redémarrage (la taille annoncée n'est gardée qu'en mémoire).
            .or_else(|| (self.record.state == DownloadState::Completed).then(|| self.durable()))
    }

    pub(super) const fn is_transferring(&self) -> bool {
        matches!(self.record.state, DownloadState::Downloading)
    }

    /// Occupe une place de la file (les captures en attente sont hors limite).
    pub(super) const fn holds_a_slot(&self) -> bool {
        !self.pending
            && matches!(
                self.record.state,
                DownloadState::Connecting | DownloadState::Downloading
            )
    }

    /// Dossier où le moteur écrit : celui du fichier partiel existant, sinon le dossier principal
    /// d'un téléchargement pas encore rangé, sinon sa destination.
    pub(super) fn work_dir(&self) -> SaveDir {
        self.record
            .partial_file
            .as_deref()
            .and_then(std::path::Path::parent)
            .and_then(|dir| SaveDir::new(dir).ok())
            .or_else(|| self.record.sort_root.clone())
            .unwrap_or_else(|| self.record.save_dir.clone())
    }

    /// Dossier où le fichier terminé est posé quand le fichier partiel vit dans le dossier de
    /// travail (ADR-0017) : le dossier principal d'un téléchargement pas encore rangé, sinon sa
    /// destination.
    fn final_dir(&self) -> SaveDir {
        self.record
            .sort_root
            .clone()
            .unwrap_or_else(|| self.record.save_dir.clone())
    }

    /// Travail confié au moteur.
    pub(super) fn job(&self, settings: &Settings, temp: Option<&SaveDir>) -> Job {
        let mut request = RequestContext::new(self.record.url.clone());
        request.referer.clone_from(&self.record.page_url);
        request.cookie = self.browser.cookie.clone().map(tresse_engine::Secret::new);
        request.user_agent.clone_from(&self.browser.user_agent);
        Job {
            id: self.record.id,
            request,
            save_dir: if temp.is_some() {
                self.final_dir()
            } else {
                self.work_dir()
            },
            work_dir: temp.cloned(),
            file_name: self.record.file_name.clone(),
            connections: settings.connections_per_download,
            origin: super::media::origin_note(settings),
            resume: self.record.partial_file.clone().map(|partial_file| Resume {
                plan: self.record.plan.clone(),
                received: self.record.downloaded_without_plan,
                validator: self
                    .record
                    .validators
                    .etag
                    .clone()
                    .or_else(|| self.record.validators.last_modified.clone()),
                partial_file,
            }),
        }
    }

    /// Travail confié à yt-dlp (vidéo seulement).
    pub(super) fn media_job(
        &self,
        settings: &Settings,
        temp: Option<&SaveDir>,
    ) -> Option<MediaJob> {
        let DownloadKind::Media(options) = &self.record.kind else {
            return None;
        };
        Some(MediaJob {
            id: self.record.id,
            url: self.record.url.clone(),
            referer: self.record.page_url.clone(),
            user_agent: self.browser.user_agent.clone(),
            save_dir: self.record.save_dir.clone(),
            temp_dir: temp.cloned(),
            options: options.clone(),
            connections: settings.connections_per_download,
            speed_limit: settings.speed_limit,
            cookies: settings.cookies_from_browser,
            origin: super::media::origin_note(settings),
        })
    }

    fn display_name(&self) -> String {
        if let Some(name) = &self.record.file_name {
            return name.as_str().to_owned();
        }
        if let DownloadKind::Media(options) = &self.record.kind
            && let Some(title) = options
                .title
                .as_ref()
                .map(|title| title.as_str().to_owned())
                .or_else(|| self.media_title.clone())
        {
            return title;
        }
        parse_http_url(self.record.url.as_str())
            .ok()
            .and_then(|parsed| parsed.file_name)
            .unwrap_or_else(|| self.record.url.host().to_owned())
    }

    fn status(&self) -> api::DownloadStatus {
        if self.pending {
            return api::DownloadStatus::PendingConfirmation;
        }
        match self.record.state {
            DownloadState::PendingConfirmation => api::DownloadStatus::PendingConfirmation,
            DownloadState::Queued => api::DownloadStatus::Queued,
            DownloadState::Connecting => api::DownloadStatus::Connecting,
            DownloadState::Downloading => api::DownloadStatus::Downloading,
            DownloadState::Retrying(_) => api::DownloadStatus::Retrying,
            // Un retrait n'est jamais montré : l'élément quitte la liste.
            DownloadState::Paused | DownloadState::Removed => api::DownloadStatus::Paused,
            DownloadState::Failed(_) => api::DownloadStatus::Failed,
            DownloadState::Completed => api::DownloadStatus::Completed,
        }
    }

    fn segments(&self) -> Option<Vec<api::SegmentSnapshot>> {
        let plan = self.record.plan.as_ref()?;
        Some(
            plan.segments()
                .iter()
                .zip(1_u16..)
                .map(|(segment, number)| api::SegmentSnapshot {
                    start: segment.range().start(),
                    end: segment.range().end_inclusive(),
                    downloaded: segment.downloaded().get(),
                    // Une couleur par connexion : 16 au plus.
                    connection: (number - 1) % 16 + 1,
                })
                .collect(),
        )
    }

    fn eta(&self, speed: u64) -> Option<u64> {
        let remaining = self.total()?.checked_sub(self.received())?;
        (speed > 0).then(|| remaining.div_ceil(speed))
    }

    /// Adresse donnée, puis adresse atteinte après redirections.
    fn urls(&self) -> impl Iterator<Item = &HttpUrl> {
        std::iter::once(&self.record.url).chain(self.final_url.as_ref())
    }

    /// État complet pour l'interface.
    pub(super) fn snapshot(&self) -> api::DownloadSnapshot {
        let transferring = self.is_transferring() && !self.moving;
        let speed = transferring.then(|| self.meter.speed());
        api::DownloadSnapshot {
            id: id_to_api(self.record.id),
            display_name: self.display_name(),
            source_host: self.record.url.host().to_owned(),
            unencrypted: self.urls().any(HttpUrl::is_unencrypted),
            local_network: self.urls().any(HttpUrl::is_local_network),
            kind: match self.record.kind {
                DownloadKind::File => api::DownloadKind::File,
                // Vidéo, ou toute nature future : passe par un outil d'extraction.
                _ => api::DownloadKind::Media,
            },
            category: category_to_api(self.record.category),
            status: self.status(),
            status_detail: if self.moving {
                Some("Déplacement du fichier...".to_owned())
            } else if self.awaiting_tools {
                Some(INSTALLING.to_owned())
            } else {
                self.media_phase.clone()
            },
            save_dir: self
                .record
                .save_dir
                .as_path()
                .to_string_lossy()
                .into_owned(),
            file_name: self
                .record
                .file_name
                .as_ref()
                .map(|n| n.as_str().to_owned()),
            total_bytes: self.total(),
            downloaded_bytes: self.received(),
            speed_bytes_per_second: speed,
            eta_seconds: speed.and_then(|speed| self.eta(speed)),
            resumable: self.record.ranges == RangeSupport::Supported,
            segments: self.segments(),
            retry_at: match self.record.state {
                DownloadState::Retrying(at) => Some(stamp(at.unix_millis())),
                _ => None,
            },
            failure: self.record.failure.as_ref().map(|failure| api::Failure {
                kind: failure_kind_to_api(failure.kind()),
                message: failure.message().to_owned(),
                server_detail: failure.server_detail().map(str::to_owned),
                attempts: self.record.attempts,
                kept_bytes: self.durable(),
            }),
            created_at: stamp(self.record.created_at),
            completed_at: self.record.completed_at.map(stamp),
        }
    }

    /// Progression pour l'événement `progress`.
    pub(super) fn tick(&self) -> api::ProgressTick {
        let speed = self.meter.speed();
        api::ProgressTick {
            id: id_to_api(self.record.id),
            downloaded_bytes: self.received(),
            speed_bytes_per_second: speed,
            eta_seconds: self.eta(speed),
            segments: self.segments(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Entry, Meter};
    use tokio::time::Instant;
    use tresse_core::{
        ByteCount, Category, DownloadId, DownloadKind, DownloadState, HttpUrl, RangeSupport,
        SaveDir,
    };
    use tresse_store::{StoredDownload, Validators};

    fn record(url: &str) -> StoredDownload {
        StoredDownload {
            id: DownloadId::from_uuid(uuid::Uuid::from_u128(7)).unwrap(),
            url: HttpUrl::parse(url).unwrap(),
            page_url: None,
            file_name: None,
            save_dir: SaveDir::new(std::env::temp_dir()).unwrap(),
            category: Category::Other,
            kind: DownloadKind::File,
            state: DownloadState::Completed,
            failure: None,
            plan: None,
            downloaded_without_plan: ByteCount::new(1234),
            ranges: RangeSupport::Unsupported,
            validators: Validators::default(),
            attempts: 0,
            created_at: 0,
            completed_at: Some(0),
            partial_file: None,
            sort_root: None,
        }
    }

    #[test]
    fn a_completed_download_without_plan_keeps_its_size_after_a_restart() {
        let snapshot = Entry::new(record("https://exemple.org/f.bin")).snapshot();
        assert_eq!(
            (snapshot.total_bytes, snapshot.downloaded_bytes),
            (Some(1234), 1234)
        );
    }

    #[test]
    fn plain_http_and_local_addresses_are_flagged_even_after_a_redirect() {
        let snapshot = Entry::new(record("https://exemple.org/f.bin")).snapshot();
        assert!(!snapshot.unencrypted && !snapshot.local_network);
        let snapshot = Entry::new(record("http://192.168.1.1/f.bin")).snapshot();
        assert!(snapshot.unencrypted && snapshot.local_network);
        // Adresse publique chiffrée redirigée vers le réseau local, en clair (T17, T31).
        let mut entry = Entry::new(record("https://exemple.org/f.bin"));
        entry.final_url = Some(HttpUrl::parse("http://routeur/f.bin").unwrap());
        let snapshot = entry.snapshot();
        assert!(snapshot.unencrypted && snapshot.local_network);
    }

    #[test]
    fn speed_is_averaged_over_the_window() {
        let start = Instant::now();
        let mut meter = Meter::default();
        assert_eq!(meter.speed(), 0);
        for step in 0..=8_u64 {
            // 1 Mio toutes les 250 ms = 4 Mio/s.
            meter.record(
                start + Duration::from_millis(250 * step),
                step * 1024 * 1024,
            );
        }
        assert_eq!(meter.speed(), 4 * 1024 * 1024);
        // Reprise depuis zéro : la mesure repart.
        meter.record(start + Duration::from_millis(2500), 0);
        assert_eq!(meter.speed(), 0);
    }
}
