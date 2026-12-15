//! Suivi des transferts : lancement, progression, fin, échec et nouvelle tentative, déplacement
//! du fichier terminé, arrêt propre.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tresse_api::BackendEvent;
use tresse_core::{
    ByteCount, DownloadEvent, DownloadId, DownloadKind, DownloadState, ErrorKind, Failure,
    FileName, RetryAt, RetryDecision, SaveDir, SegmentPlan, category_from_names, messages,
    save_dir_for,
};
use tresse_engine::{EngineError, Finished, RemoteFile, Update};
use tresse_store::{Progress, Validators};

use super::commands::delete_files;
use super::convert::id_to_api;
use super::entry::Running;
use super::runner::Runner;
use super::{Internal, Queue, SHUTDOWN_BUDGET, answer, now_millis};
use crate::handle::Reply;
use crate::rules::parse_http_url;

/// Échec présenté à l'utilisateur, d'après ce que le moteur a constaté.
fn failure_of(error: &EngineError) -> Failure {
    let observed = error.observed();
    Failure::new(observed.kind(), &messages::describe(observed))
        .unwrap_or_else(|_| Failure::generic(observed.kind()))
}

impl<R: Runner> Queue<R> {
    /// Lance la tâche de transfert ; ses nouvelles arrivent par `Internal`, dans l'ordre, la fin
    /// en dernier.
    pub(super) fn launch(&mut self, index: usize) {
        let media = self
            .entries
            .get(index)
            .is_some_and(|entry| matches!(entry.record.kind, DownloadKind::Media(_)));
        if media {
            self.launch_media(index);
            return;
        }
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        let cancel = CancellationToken::new();
        let (updates, mut rx) = mpsc::unbounded_channel();
        let run = self.runner.run(
            entry.job(&self.settings, self.temp.as_ref()),
            updates,
            cancel.clone(),
        );
        let internal = self.internal.clone();
        let id = entry.record.id;
        tracing::info!(id = %id, adresse = %entry.record.url.redacted(), "téléchargement lancé");
        entry.running = Some(Running {
            cancel,
            stopping: false,
        });
        entry.live = entry.durable();
        entry.meter.clear();
        tokio::spawn(async move {
            let forward = async {
                while let Some(update) = rx.recv().await {
                    // L'acteur est parti (arrêt) : plus personne à prévenir.
                    let _ = internal.send(Internal::Update(id, update));
                }
            };
            let (result, ()) = tokio::join!(run, forward);
            let _ = internal.send(Internal::Done(id, result));
        });
    }

    pub(super) async fn on_internal(&mut self, message: Internal) {
        match message {
            Internal::Update(id, update) => self.on_update(id, update).await,
            Internal::Done(id, result) => self.on_done(id, result).await,
            Internal::Media(id, update) => self.on_media_update(id, update).await,
            Internal::MediaDone(id, result) => self.on_media_done(id, result).await,
            Internal::ToolsProgress(step) => self.on_tools_progress(step),
            Internal::ToolsInstalled(result) => self.on_tools_installed(result).await,
            Internal::Analyzed { key, result, reply } => self.on_analyzed(key, result, reply),
            Internal::Releases(result) => self.on_releases(result).await,
            Internal::Moved {
                id,
                from,
                result,
                reply,
            } => self.on_moved(id, &from, result, reply).await,
        }
    }

    async fn on_update(&mut self, id: DownloadId, update: Update) {
        let Some(index) = self.find(id) else {
            // Retiré pendant que son transfert s'arrête : son fichier partiel sera supprimé.
            if let (Some(leaving), Update::Started { partial_file, .. }) =
                (self.leaving.get_mut(&id), &update)
            {
                leaving.partials.push(partial_file.clone());
            }
            return;
        };
        match update {
            Update::Started {
                remote,
                file_name,
                partial_file,
            } => {
                self.on_started(index, &remote, file_name, partial_file)
                    .await;
            }
            Update::Live { received } => {
                if let Some(entry) = self.entries.get_mut(index) {
                    entry.live = received.get();
                    entry.meter.record(Instant::now(), received.get());
                }
            }
            Update::Progress { plan, received } => self.on_progress(index, plan, received),
        }
    }

    async fn on_started(
        &mut self,
        index: usize,
        remote: &RemoteFile,
        file_name: FileName,
        partial_file: PathBuf,
    ) {
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        if let Some(root) = entry.record.sort_root.take() {
            // Le nom tiré de l'adresse ne disait rien du type : le nom du serveur décide (REL-14),
            // dans le dossier principal noté à l'ajout (REL-19).
            let url_name = parse_http_url(entry.record.url.as_str())
                .ok()
                .and_then(|parsed| parsed.file_name)
                .map(|name| FileName::sanitize(&name));
            let category = category_from_names(url_name.as_ref(), Some(&file_name));
            entry.record.category = category;
            entry.record.save_dir =
                save_dir_for(&root, tresse_core::Sorting::ByCategory, None, category);
        }
        if entry.record.file_name.is_none() {
            entry.record.file_name = Some(file_name.clone());
        }
        entry.engine_name = Some(file_name);
        entry.final_url = (remote.url != entry.record.url).then(|| remote.url.clone());
        entry.record.partial_file = Some(partial_file);
        entry.record.ranges = remote.ranges;
        // Validateur fort seulement (`If-Range`) : ETag entre guillemets, sinon date.
        let etag = remote.validator.clone().filter(|v| v.starts_with('"'));
        entry.record.validators = Validators {
            last_modified: remote.validator.clone().filter(|_| etag.is_none()),
            etag,
        };
        entry.record.announced_size = remote.size;
        let _ = self.transition(index, DownloadEvent::ProbeSucceeded);
        // Base indisponible : l'état en mémoire reste juste, le prochain enregistrement rattrape.
        let _ = self.save(index).await;
        self.changed(index);
    }

    fn on_progress(&mut self, index: usize, plan: Option<SegmentPlan>, received: ByteCount) {
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        let before = entry.durable();
        entry.record.plan = plan;
        entry.record.downloaded_without_plan = received;
        if entry.durable() > before {
            // Progrès : le compte des échecs consécutifs sans progrès repart de zéro (ERR-04).
            entry.record.attempts = 0;
        }
        let stored = entry.stored();
        self.handle.save_progress(Progress {
            id: stored.id,
            state: stored.state,
            plan: stored.plan,
            downloaded_without_plan: stored.downloaded_without_plan,
            announced_size: stored.announced_size,
            attempts: stored.attempts,
        });
    }

    async fn on_done(&mut self, id: DownloadId, result: Result<Finished, EngineError>) {
        if let Some(leaving) = self.leaving.remove(&id) {
            let mut doomed = leaving.partials;
            if let (Ok(finished), true) = (&result, leaving.delete_completed) {
                doomed.push(finished.path.clone());
            }
            delete_files(doomed);
            return;
        }
        let Some(index) = self.find(id) else {
            return;
        };
        let mut stopping = false;
        if let Some(entry) = self.entries.get_mut(index) {
            stopping = entry.running.take().is_some_and(|running| running.stopping);
            entry.meter.clear();
            entry.live = entry.durable();
        }
        match result {
            Ok(finished) => self.on_finished(index, finished).await,
            // Pause, retrait ou fermeture : rien à signaler, la progression est gardée.
            Err(_) if stopping => {}
            Err(EngineError::Cancelled) => {}
            Err(error) => {
                self.on_failed(index, error.kind(), failure_of(&error))
                    .await;
            }
        }
        self.fill_queue();
    }

    /// Fichier complet : en place s'il est déjà à sa destination, déplacé sinon (dossier ou nom
    /// changé en route, rangement décidé à la sonde).
    pub(super) async fn on_finished(&mut self, index: usize, finished: Finished) {
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        if entry.record.plan.is_none() {
            entry.record.downloaded_without_plan = finished.size;
        }
        let wanted_dir = entry.record.save_dir.clone();
        let wanted_name = entry
            .record
            .file_name
            .clone()
            .unwrap_or_else(|| finished.file_name.clone());
        let renamed = entry.engine_name.as_ref() != Some(&wanted_name);
        let in_place = finished.path.parent() == Some(wanted_dir.as_path());
        if in_place && !renamed {
            self.complete(index, &finished.path, finished.file_name)
                .await;
        } else {
            self.spawn_move(index, finished.path, wanted_dir, wanted_name, None);
            self.changed(index);
        }
    }

    /// Terminé : fichier à sa place, événements `downloadChanged` puis `downloadFinished`.
    async fn complete(&mut self, index: usize, path: &Path, name: FileName) {
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        tracing::info!(id = %entry.record.id, "téléchargement terminé");
        if let Some(dir) = path.parent().and_then(|dir| SaveDir::new(dir).ok()) {
            entry.record.save_dir = dir;
        }
        entry.record.file_name = Some(name.clone());
        entry.engine_name = Some(name);
        entry.record.sort_root = None;
        entry.record.partial_file = None;
        entry.record.failure = None;
        entry.record.attempts = 0;
        entry.record.completed_at = Some(now_millis());
        entry.retry_due = None;
        entry.moving = false;
        if !self.transition(index, DownloadEvent::Finished) {
            // Fin arrivée au moment d'une pause : le fichier est complet, il est gardé comme tel.
            if let Some(entry) = self.entries.get_mut(index) {
                entry.record.state = DownloadState::Completed;
            }
        }
        let _ = self.save(index).await;
        self.changed(index);
        if let Some(entry) = self.entries.get(index).filter(|entry| !entry.pending) {
            self.emit(BackendEvent::DownloadFinished {
                id: id_to_api(entry.record.id),
            });
        }
    }

    /// Échec d'une tentative : nouvelle tentative planifiée si l'erreur est passagère et les
    /// tentatives non épuisées (REL-04, REL-06), échec définitif sinon (REL-05).
    pub(super) async fn on_failed(&mut self, index: usize, kind: ErrorKind, failure: Failure) {
        let auto_retry = self.settings.auto_retry;
        let policy = self.settings.retry;
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        let attempts = entry.record.attempts.saturating_add(1);
        entry.record.attempts = attempts;
        entry.record.failure = Some(failure);
        let id = entry.record.id;
        let decision = match NonZeroU32::new(attempts) {
            Some(attempt) if auto_retry => policy.decide(kind, attempt),
            _ => RetryDecision::GiveUp,
        };
        match decision {
            RetryDecision::RetryAfter(delay) => {
                let millis = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
                tracing::info!(id = %id, erreur = ?kind, tentative = attempts, delai_ms = millis, "nouvelle tentative planifiée");
                let at = RetryAt::from_unix_millis(now_millis().saturating_add(millis));
                if self.transition(index, DownloadEvent::RetryLater(at))
                    && let Some(entry) = self.entries.get_mut(index)
                {
                    entry.retry_due = Some(Instant::now() + delay);
                }
                let _ = self.save(index).await;
                self.changed(index);
            }
            RetryDecision::GiveUp => {
                tracing::warn!(id = %id, erreur = ?kind, tentatives = attempts, "échec du téléchargement");
                let _ = self.transition(index, DownloadEvent::GiveUp(kind));
                let _ = self.save(index).await;
                self.changed(index);
                if let Some(entry) = self.entries.get(index).filter(|entry| !entry.pending)
                    && let Some(failure) = entry.snapshot().failure
                {
                    self.emit(BackendEvent::DownloadFailed {
                        id: id_to_api(entry.record.id),
                        failure,
                    });
                }
            }
        }
    }

    /// Les nouvelles tentatives arrivées à échéance repassent en file.
    pub(super) fn on_retry_due(&mut self) {
        let now = Instant::now();
        for index in 0..self.entries.len() {
            let due = self
                .entries
                .get(index)
                .and_then(|entry| entry.retry_due)
                .is_some_and(|due| due <= now);
            if due {
                if let Some(entry) = self.entries.get_mut(index) {
                    entry.retry_due = None;
                }
                if self.transition(index, DownloadEvent::RetryTimeReached) {
                    self.changed(index);
                    // Une capture en attente de confirmation est hors limite : elle repart seule.
                    if self.entries.get(index).is_some_and(|entry| entry.pending) {
                        self.begin(index);
                    }
                }
            }
        }
        self.fill_queue();
    }

    /// Déplace un fichier terminé sur un fil bloquant ; la fin arrive par `Internal::Moved`.
    pub(super) fn spawn_move(
        &mut self,
        index: usize,
        from: PathBuf,
        dir: SaveDir,
        name: FileName,
        reply: Option<Reply<tresse_api::DownloadSnapshot>>,
    ) {
        let Some(entry) = self.entries.get_mut(index) else {
            if let Some(reply) = reply {
                answer(reply, Err(tresse_api::ApiError::not_found()));
            }
            return;
        };
        entry.moving = true;
        let id = entry.record.id;
        let internal = self.internal.clone();
        tokio::task::spawn_blocking(move || {
            let result = super::files::move_file(&from, &dir, &name);
            let _ = internal.send(Internal::Moved {
                id,
                from,
                result,
                reply,
            });
        });
    }

    async fn on_moved(
        &mut self,
        id: DownloadId,
        from: &Path,
        result: std::io::Result<(PathBuf, FileName)>,
        reply: Option<Reply<tresse_api::DownloadSnapshot>>,
    ) {
        let Some(index) = self.find(id) else {
            if let Some(reply) = reply {
                answer(reply, Err(tresse_api::ApiError::not_found()));
            }
            return;
        };
        let was_completed = self
            .entries
            .get(index)
            .is_some_and(|entry| entry.record.state == DownloadState::Completed);
        let moved = result.is_ok();
        // Déplacement impossible : le fichier complet reste où il est, et le dit.
        let (path, name) = result.unwrap_or_else(|_| {
            let name = from
                .file_name()
                .and_then(|name| name.to_str())
                .map_or_else(|| FileName::sanitize(""), FileName::sanitize);
            (from.to_path_buf(), name)
        });
        if was_completed {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.moving = false;
                if let Some(dir) = path.parent().and_then(|dir| SaveDir::new(dir).ok()) {
                    entry.record.save_dir = dir;
                }
                entry.record.file_name = Some(name);
            }
            let _ = self.save(index).await;
            self.changed(index);
        } else {
            self.complete(index, &path, name).await;
        }
        if let Some(reply) = reply {
            let result = if moved {
                self.snapshot(index)
            } else {
                Err(tresse_api::ApiError::new(
                    tresse_api::ErrorCode::Internal,
                    "Impossible de déplacer le fichier : il est resté dans son dossier.",
                ))
            };
            answer(reply, result);
        }
        // Le fichier est en place : sa place dans la file se libère.
        self.fill_queue();
    }

    /// Arrêt propre (NEW-23) : plus aucun départ, transferts arrêtés (leur progression durable est
    /// publiée avant la fin de leur tâche), déplacements attendus, base vidée puis fermée ; le tout
    /// en moins de 5 secondes.
    pub(super) async fn shutdown(&mut self, internal: &mut mpsc::UnboundedReceiver<Internal>) {
        self.closing = true;
        self.media.stop();
        for entry in &mut self.entries {
            entry.retry_due = None;
            if let Some(running) = entry.running.as_mut() {
                running.stop();
            }
        }
        let deadline = Instant::now() + SHUTDOWN_BUDGET;
        while self
            .entries
            .iter()
            .any(|entry| entry.running.is_some() || entry.moving)
            || !self.leaving.is_empty()
        {
            match tokio::time::timeout_at(deadline, internal.recv()).await {
                Ok(Some(message)) => self.on_internal(message).await,
                _ => break,
            }
        }
        let _ = self.handle.flush().await;
        if let Some(store) = self.store.take() {
            let _ = store.close().await;
        }
    }
}
