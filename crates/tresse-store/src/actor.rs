//! Acteur de la base : un fil dédié possède l'unique connexion (ADR-0003).
//!
//! Les commandes passent par une file bornée ; les progressions ne passent pas par la file : la
//! dernière de chaque téléchargement attend dans une table et toutes sont écrites ensemble, au plus
//! une fois par seconde. Chaque envoi est numéroté : une sauvegarde complète remplace seulement les
//! progressions plus anciennes qu'elle.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;
use tresse_core::{DownloadId, Settings};

use crate::StoreError;
use crate::db::{Db, LoadedDownloads, LoadedSettings, OpenReport};
use crate::records::{Progress, StoredDownload};

/// Écriture des progressions en attente, au plus une fois par cet intervalle.
pub const FLUSH_EVERY: Duration = Duration::from_secs(1);
/// Taille de la file de commandes.
const QUEUE: usize = 256;

type Reply<T> = oneshot::Sender<Result<T, StoreError>>;
type Pending = Arc<Mutex<HashMap<DownloadId, (u64, Progress)>>>;

enum Command {
    SaveDownload {
        download: Box<StoredDownload>,
        seq: u64,
        reply: Reply<()>,
    },
    Remove {
        id: DownloadId,
        seq: u64,
        reply: Reply<()>,
    },
    SaveSettings(Box<Settings>, Reply<()>),
    Meta(String, Reply<Option<String>>),
    SetMeta(String, String, Reply<()>),
    Flush(Reply<()>),
    Close(Reply<()>),
}

/// Ce que l'ouverture a trouvé.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opened {
    /// Base neuve, base abîmée mise de côté.
    pub report: OpenReport,
    /// Téléchargements enregistrés (états tels qu'enregistrés : au service d'appliquer
    /// `DownloadState::after_restart`).
    pub downloads: LoadedDownloads,
    /// Réglages enregistrés (à normaliser par le domaine).
    pub settings: LoadedSettings,
}

/// Propriétaire de la base : garde le fil de l'acteur, à fermer à l'arrêt.
#[derive(Debug)]
pub struct Store {
    handle: StoreHandle,
    thread: JoinHandle<()>,
}

/// Accès à la base, clonable, utilisable depuis du code asynchrone sans le bloquer.
#[derive(Debug, Clone)]
pub struct StoreHandle {
    commands: SyncSender<Command>,
    pending: Pending,
    seq: Arc<AtomicU64>,
}

impl Store {
    /// Ouvre la base (synchrone : au démarrage, avant de servir), lit son contenu puis lance
    /// l'acteur.
    pub fn open(path: &Path) -> Result<(Self, Opened), StoreError> {
        let (db, report) = Db::open(path)?;
        let opened = Opened {
            report,
            downloads: db.load_downloads()?,
            settings: db.load_settings()?,
        };
        let (commands, receiver) = mpsc::sync_channel(QUEUE);
        let pending: Pending = Arc::default();
        let actor_pending = Arc::clone(&pending);
        let thread = std::thread::Builder::new()
            .name("tresse-base".to_owned())
            .spawn(move || run(db, &receiver, &actor_pending))?;
        let handle = StoreHandle {
            commands,
            pending,
            seq: Arc::default(),
        };
        Ok((Self { handle, thread }, opened))
    }

    /// Accès pour le service.
    pub fn handle(&self) -> StoreHandle {
        self.handle.clone()
    }

    /// Écrit ce qui attend, arrête l'acteur et attend la fin de son fil.
    pub async fn close(self) -> Result<(), StoreError> {
        let result = self.handle.ask(Command::Close).await;
        let thread = self.thread;
        let joined = tokio::task::spawn_blocking(move || thread.join()).await;
        match (result, joined) {
            (Ok(()), Ok(Ok(()))) => Ok(()),
            (Err(error), _) => Err(error),
            (Ok(()), _) => Err(StoreError::Closed),
        }
    }
}

impl StoreHandle {
    /// Enregistre un téléchargement complet (création, changement d'état important, fin).
    pub async fn save_download(&self, download: StoredDownload) -> Result<(), StoreError> {
        let seq = self.next_seq();
        self.ask(|reply| Command::SaveDownload {
            download: Box::new(download),
            seq,
            reply,
        })
        .await
    }

    /// Note la progression d'un téléchargement actif ; écrite avec les autres au plus une fois par
    /// seconde (la dernière gagne). Ne bloque jamais.
    pub fn save_progress(&self, progress: Progress) {
        let seq = self.next_seq();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(progress.id, (seq, progress));
    }

    /// Retire un téléchargement.
    pub async fn remove(&self, id: DownloadId) -> Result<(), StoreError> {
        let seq = self.next_seq();
        self.ask(|reply| Command::Remove { id, seq, reply }).await
    }

    /// Enregistre les réglages.
    pub async fn save_settings(&self, settings: Settings) -> Result<(), StoreError> {
        self.ask(|reply| Command::SaveSettings(Box::new(settings), reply))
            .await
    }

    /// Valeur d'une clé de `meta` (import d'IDM-REA fait, etc.).
    pub async fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let key = key.to_owned();
        self.ask(|reply| Command::Meta(key, reply)).await
    }

    /// Écrit une clé de `meta`.
    pub async fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        let (key, value) = (key.to_owned(), value.to_owned());
        self.ask(|reply| Command::SetMeta(key, value, reply)).await
    }

    /// Écrit tout de suite les progressions en attente.
    pub async fn flush(&self) -> Result<(), StoreError> {
        self.ask(Command::Flush).await
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed)
    }

    async fn ask<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Result<T, StoreError> {
        let (reply, answer) = oneshot::channel();
        match self.commands.try_send(command(reply)) {
            Ok(()) => answer.await.unwrap_or(Err(StoreError::Closed)),
            Err(TrySendError::Full(_)) => Err(StoreError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(StoreError::Closed),
        }
    }
}

fn run(mut db: Db, commands: &Receiver<Command>, pending: &Pending) {
    let mut last_flush = Instant::now();
    loop {
        let wait = FLUSH_EVERY.saturating_sub(last_flush.elapsed());
        match commands.recv_timeout(wait) {
            Ok(Command::Close(reply)) => {
                // L'appelant attend peut-être encore ; s'il est parti, rien à faire.
                let _ = reply.send(flush(&mut db, pending));
                return;
            }
            Ok(command) => execute(&mut db, pending, command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // Plus personne pour lire une erreur : on écrit ce qui peut l'être et on s'arrête.
                let _ = flush(&mut db, pending);
                return;
            }
        }
        if last_flush.elapsed() >= FLUSH_EVERY {
            // Une progression perdue est remplacée par la suivante ; l'état final passe par
            // `save_download`.
            let _ = flush(&mut db, pending);
            last_flush = Instant::now();
        }
    }
}

fn execute(db: &mut Db, pending: &Pending, command: Command) {
    // Une réponse que personne n'attend plus (appelant annulé) est sans conséquence : `send` échoue
    // alors et la valeur est abandonnée.
    match command {
        Command::SaveDownload {
            download,
            seq,
            reply,
        } => {
            forget_older(pending, download.id, seq);
            let _ = reply.send(db.save_download(&download));
        }
        Command::Remove { id, seq, reply } => {
            forget_older(pending, id, seq);
            let _ = reply.send(db.remove(id));
        }
        Command::SaveSettings(settings, reply) => {
            let _ = reply.send(db.save_settings(&settings));
        }
        Command::Meta(key, reply) => {
            let _ = reply.send(db.meta(&key));
        }
        Command::SetMeta(key, value, reply) => {
            let _ = reply.send(db.set_meta(&key, &value));
        }
        Command::Flush(reply) | Command::Close(reply) => {
            let _ = reply.send(flush(db, pending));
        }
    }
}

/// Oublie la progression en attente d'un téléchargement si elle est plus ancienne que `seq`.
fn forget_older(pending: &Pending, id: DownloadId, seq: u64) {
    let mut map = pending.lock().unwrap_or_else(PoisonError::into_inner);
    if map.get(&id).is_some_and(|(at, _)| *at < seq) {
        map.remove(&id);
    }
}

fn flush(db: &mut Db, pending: &Pending) -> Result<(), StoreError> {
    let batch: Vec<Progress> =
        std::mem::take(&mut *pending.lock().unwrap_or_else(PoisonError::into_inner))
            .into_values()
            .map(|(_, progress)| progress)
            .collect();
    db.save_progress(&batch)
}
