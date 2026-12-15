//! Téléchargement direct (phase 2, T2.9) : un fichier, sans file d'attente, pour `tresse-cli get`,
//! les bancs et le test des arrêts brutaux.
//!
//! Avec une base d'état, la progression durable y est enregistrée au fil de l'eau (au plus une
//! écriture par seconde) et un nouvel appel pour la même adresse et le même dossier reprend là où
//! le précédent s'est arrêté, même s'il a été tué.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tresse_core::{
    ByteCount, Category, ConnectionCount, DownloadId, DownloadKind, DownloadState, HttpUrl,
    RangeSupport, SaveDir, SpeedLimit,
};
use tresse_engine::{
    ClientConfig, Engine, EngineError, EngineOptions, Job, OriginNote, RequestContext, Resume,
    Update,
};
use tresse_store::{Progress, Store, StoreError, StoreHandle, StoredDownload, Validators};

/// Demande de téléchargement direct.
#[derive(Debug, Clone)]
pub struct GetRequest {
    /// Adresse.
    pub url: HttpUrl,
    /// Dossier.
    pub dir: SaveDir,
    /// Connexions.
    pub connections: ConnectionCount,
    /// Limite de vitesse.
    pub limit: SpeedLimit,
    /// Base d'état, pour reprendre après une interruption.
    pub state: Option<PathBuf>,
}

/// Nouvelles du téléchargement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetEvent {
    /// Fichier connu.
    Started {
        /// Nom retenu.
        file_name: String,
        /// Taille, si connue.
        size: Option<u64>,
        /// Octets déjà là au départ (reprise).
        resumed_from: u64,
    },
    /// Progression durable.
    Progress {
        /// Octets synchronisés sur le disque.
        received: u64,
        /// Taille, si connue.
        total: Option<u64>,
    },
}

/// Téléchargement terminé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetOutcome {
    /// Fichier final.
    pub path: PathBuf,
    /// Taille.
    pub size: u64,
}

/// Erreur d'un téléchargement direct.
#[derive(Debug, thiserror::Error)]
pub enum GetError {
    /// Moteur.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// Base d'état.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Télécharge `request.url` dans `request.dir`.
pub async fn get(
    request: GetRequest,
    mut events: impl FnMut(GetEvent),
) -> Result<GetOutcome, GetError> {
    let store = match &request.state {
        Some(path) => Some(Store::open(path)?),
        None => None,
    };
    let done = store
        .as_ref()
        .and_then(|(_, opened)| already_done(&opened.downloads.downloads, &request));
    if let Some(done) = done {
        // Même commande relancée après la fin (même tuée juste après) : rien à refaire.
        if let Some((store, _)) = store {
            store.close().await?;
        }
        return Ok(done);
    }
    let previous = store.as_ref().and_then(|(_, opened)| {
        opened
            .downloads
            .downloads
            .iter()
            .find(|d| {
                d.url == request.url
                    && d.save_dir == request.dir
                    && d.state != DownloadState::Completed
            })
            .cloned()
    });
    let mut recorder = Recorder {
        id: previous.as_ref().map_or_else(new_id, |d| d.id),
        request: request.clone(),
        handle: store.as_ref().map(|(store, _)| store.handle()),
        resumed_from: previous
            .as_ref()
            .and_then(|d| d.plan.as_ref())
            .map_or(0, |plan| plan.downloaded().get()),
        record: previous.clone(),
    };
    let job = Job {
        id: recorder.id,
        request: RequestContext::new(request.url.clone()),
        save_dir: request.dir.clone(),
        work_dir: None,
        file_name: previous.as_ref().and_then(|d| d.file_name.clone()),
        connections: request.connections,
        resume: previous.as_ref().and_then(resume_of),
        // Ligne de commande : la marque Web seule, sans attribut d'origine sous Linux.
        origin: OriginNote::MarkOnly,
    };
    let engine = Engine::new(
        &ClientConfig::default(),
        request.limit,
        EngineOptions::default(),
    )?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    // Le futur emprunte `tx` : il est détruit avant que l'entrée soit relâchée.
    let result = {
        let run = engine.run(job, &tx, &cancel);
        tokio::pin!(run);
        loop {
            tokio::select! {
                result = &mut run => break result,
                Some(update) = rx.recv() => recorder.apply(&update, &mut events).await?,
            }
        }
    };
    drop(tx);
    while let Some(update) = rx.recv().await {
        recorder.apply(&update, &mut events).await?;
    }
    let outcome = match result {
        Ok(finished) => {
            recorder.complete(&finished).await?;
            Ok(GetOutcome {
                path: finished.path,
                size: finished.size.get(),
            })
        }
        Err(error) => Err(error.into()),
    };
    if let Some((store, _)) = store {
        store.close().await?;
    }
    outcome
}

/// Téléchargement déjà terminé pour cette adresse et ce dossier, dont le fichier est encore là, à
/// la taille enregistrée.
fn already_done(downloads: &[StoredDownload], request: &GetRequest) -> Option<GetOutcome> {
    let record = downloads.iter().rev().find(|d| {
        d.url == request.url && d.save_dir == request.dir && d.state == DownloadState::Completed
    })?;
    let path = record
        .save_dir
        .as_path()
        .join(record.file_name.as_ref()?.as_str());
    let size = std::fs::metadata(&path)
        .ok()
        .filter(std::fs::Metadata::is_file)?
        .len();
    let expected = record
        .plan
        .as_ref()
        .map_or(record.downloaded_without_plan.get(), |plan| {
            plan.total().get()
        });
    (size == expected).then_some(GetOutcome { path, size })
}

/// Reprise d'un téléchargement enregistré, si son fichier partiel est connu.
fn resume_of(download: &StoredDownload) -> Option<Resume> {
    Some(Resume {
        plan: download.plan.clone(),
        received: download.downloaded_without_plan,
        validator: download
            .validators
            .etag
            .clone()
            .or_else(|| download.validators.last_modified.clone()),
        partial_file: download.partial_file.clone()?,
    })
}

/// Tient la base d'état à jour au fil des nouvelles du moteur.
struct Recorder {
    id: DownloadId,
    request: GetRequest,
    handle: Option<StoreHandle>,
    resumed_from: u64,
    record: Option<StoredDownload>,
}

impl Recorder {
    async fn apply(
        &mut self,
        update: &Update,
        events: &mut impl FnMut(GetEvent),
    ) -> Result<(), GetError> {
        match update {
            Update::Started {
                remote,
                file_name,
                partial_file,
            } => {
                let stored = StoredDownload {
                    id: self.id,
                    url: self.request.url.clone(),
                    page_url: None,
                    file_name: Some(file_name.clone()),
                    save_dir: self.request.dir.clone(),
                    category: Category::from_file_name(file_name),
                    kind: DownloadKind::File,
                    state: DownloadState::Downloading,
                    failure: None,
                    plan: self.record.as_ref().and_then(|r| r.plan.clone()),
                    downloaded_without_plan: ByteCount::ZERO,
                    announced_size: remote.size,
                    ranges: remote.ranges,
                    validators: Validators {
                        etag: remote.validator.clone().filter(|v| v.starts_with('"')),
                        last_modified: remote.validator.clone().filter(|v| !v.starts_with('"')),
                    },
                    attempts: 0,
                    created_at: self
                        .record
                        .as_ref()
                        .map_or_else(now_millis, |r| r.created_at),
                    completed_at: None,
                    partial_file: Some(partial_file.clone()),
                    sort_root: None,
                };
                if let Some(handle) = &self.handle {
                    handle.save_download(stored.clone()).await?;
                }
                self.record = Some(stored);
                events(GetEvent::Started {
                    file_name: file_name.to_string(),
                    size: remote.size.map(ByteCount::get),
                    resumed_from: if remote.ranges == RangeSupport::Supported {
                        self.resumed_from
                    } else {
                        0
                    },
                });
            }
            // Progression en direct : rien à enregistrer.
            Update::Live { .. } => {}
            Update::Progress { plan, received } => {
                if let Some(stored) = self.record.as_mut() {
                    stored.plan.clone_from(plan);
                    stored.downloaded_without_plan = *received;
                }
                if let Some(handle) = &self.handle {
                    handle.save_progress(Progress {
                        id: self.id,
                        state: DownloadState::Downloading,
                        plan: plan.clone(),
                        downloaded_without_plan: *received,
                        announced_size: self.record.as_ref().and_then(|r| r.announced_size),
                        attempts: 0,
                    });
                }
                events(GetEvent::Progress {
                    received: plan
                        .as_ref()
                        .map_or(received.get(), |p| p.downloaded().get()),
                    total: plan.as_ref().map(|p| p.total().get()),
                });
            }
        }
        Ok(())
    }

    async fn complete(&mut self, finished: &tresse_engine::Finished) -> Result<(), GetError> {
        if let (Some(handle), Some(mut done)) = (&self.handle, self.record.take()) {
            done.state = DownloadState::Completed;
            done.file_name = Some(finished.file_name.clone());
            done.completed_at = Some(now_millis());
            done.partial_file = None;
            handle.save_download(done).await?;
        }
        Ok(())
    }
}

fn new_id() -> DownloadId {
    loop {
        // Un UUID v4 n'est jamais nul : la boucle ne tourne qu'une fois.
        if let Ok(id) = DownloadId::from_uuid(uuid::Uuid::new_v4()) {
            return id;
        }
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Dossier par défaut : le dossier courant.
pub fn current_dir() -> Option<SaveDir> {
    std::env::current_dir()
        .ok()
        .and_then(|dir| SaveDir::new(dir).ok())
}

/// Base d'état par défaut de la ligne de commande, dans le dossier des téléchargements.
pub fn default_state(dir: &SaveDir) -> PathBuf {
    dir.as_path().join(".tresse-etat.db")
}
