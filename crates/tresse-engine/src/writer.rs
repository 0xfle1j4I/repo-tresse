//! Écrivain disque d'un téléchargement (T2.5, ADR-0005).
//!
//! Les connexions envoient `(segment, position, octets)` par un canal borné (contre-pression) ; un
//! fil bloquant écrit à la bonne position, puis, toutes les 2 s ou tous les 256 Mio, fait
//! `sync_data` AVANT de publier la progression : la progression publiée ne dépasse jamais les
//! données synchronisées sur le disque (NEW-04).

use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::EngineError;

/// Bloc reçu par une connexion.
#[derive(Debug)]
pub struct Block {
    /// Début du segment (clé stable : le début d'un segment ne change jamais).
    pub segment: u64,
    /// Position dans le fichier.
    pub offset: u64,
    /// Octets.
    pub data: Bytes,
}

/// Progression devenue durable : octets synchronisés par segment depuis le rapport précédent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Synced(pub BTreeMap<u64, u64>);

/// Rythme de synchronisation.
#[derive(Debug, Clone, Copy)]
pub struct SyncPolicy {
    /// Au plus cet intervalle entre deux synchronisations.
    pub every: Duration,
    /// Ou dès que ce nombre d'octets attend.
    pub bytes: u64,
}

/// Écrivain lancé.
#[derive(Debug)]
pub struct Writer {
    /// Entrée des blocs (bornée).
    pub blocks: mpsc::Sender<Block>,
    /// Fin : fichier synchronisé, ou l'erreur d'écriture.
    pub done: JoinHandle<Result<File, EngineError>>,
}

/// Lance l'écrivain sur un fil bloquant.
pub fn spawn(
    file: File,
    capacity: usize,
    policy: SyncPolicy,
    synced: mpsc::UnboundedSender<Synced>,
) -> Writer {
    let (blocks, receiver) = mpsc::channel(capacity);
    let handle = tokio::runtime::Handle::current();
    let done = tokio::task::spawn_blocking(move || run(&handle, file, receiver, policy, &synced));
    Writer { blocks, done }
}

fn run(
    handle: &tokio::runtime::Handle,
    file: File,
    mut receiver: mpsc::Receiver<Block>,
    policy: SyncPolicy,
    synced: &mpsc::UnboundedSender<Synced>,
) -> Result<File, EngineError> {
    let mut pending = Synced::default();
    let mut unsynced = 0_u64;
    let mut last_sync = Instant::now();
    loop {
        let wait = policy.every.saturating_sub(last_sync.elapsed());
        let next = handle.block_on(async { tokio::time::timeout(wait, receiver.recv()).await });
        match next {
            Ok(Some(block)) => {
                write_all_at(&file, &block.data, block.offset).map_err(EngineError::from_io)?;
                let len = u64::try_from(block.data.len()).unwrap_or(u64::MAX);
                *pending.0.entry(block.segment).or_default() += len;
                unsynced += len;
            }
            Ok(None) => break,
            // Délai écoulé : synchronisation périodique ci-dessous.
            Err(_) => {}
        }
        if !pending.0.is_empty()
            && (unsynced >= policy.bytes || last_sync.elapsed() >= policy.every)
        {
            sync(&file, &mut pending, synced)?;
            unsynced = 0;
            last_sync = Instant::now();
        }
    }
    sync(&file, &mut pending, synced)?;
    Ok(file)
}

/// `sync_data` puis publication de la progression en attente.
fn sync(
    file: &File,
    pending: &mut Synced,
    synced: &mpsc::UnboundedSender<Synced>,
) -> Result<(), EngineError> {
    if pending.0.is_empty() {
        return Ok(());
    }
    file.sync_data().map_err(EngineError::from_io)?;
    // Plus personne pour lire la progression : le téléchargement est arrêté, rien à faire.
    let _ = synced.send(std::mem::take(pending));
    Ok(())
}

/// Écrit tout `data` à la position `offset`, sans curseur partagé (section 6.5).
pub fn write_all_at(file: &File, mut data: &[u8], mut offset: u64) -> io::Result<()> {
    while !data.is_empty() {
        #[cfg(unix)]
        let written = std::os::unix::fs::FileExt::write_at(file, data, offset)?;
        #[cfg(windows)]
        let written = std::os::windows::fs::FileExt::seek_write(file, data, offset)?;
        if written == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "écriture nulle"));
        }
        data = data.get(written..).unwrap_or_default();
        offset = offset
            .checked_add(u64::try_from(written).map_err(|_| io::Error::other("taille"))?)
            .ok_or_else(|| io::Error::other("position hors limites"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bytes::Bytes;
    use tokio::sync::mpsc;

    use super::{Block, SyncPolicy, spawn};

    #[tokio::test]
    async fn new_04_progress_never_exceeds_the_data_synced_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.part");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(10).unwrap();
        let (synced_tx, mut synced_rx) = mpsc::unbounded_channel();
        let policy = SyncPolicy {
            every: Duration::from_secs(60),
            bytes: 1 << 30,
        };
        let writer = spawn(file, 4, policy, synced_tx);
        for (offset, data) in [(5_u64, "fghij"), (0, "abcde")] {
            writer
                .blocks
                .send(Block {
                    segment: offset,
                    offset,
                    data: Bytes::from_static(data.as_bytes()),
                })
                .await
                .unwrap();
        }
        drop(writer.blocks);
        writer.done.await.unwrap().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abcdefghij");
        let report = synced_rx.recv().await.unwrap();
        assert_eq!(report.0.get(&0), Some(&5));
        assert_eq!(report.0.get(&5), Some(&5));
    }

    #[tokio::test]
    async fn progress_is_published_periodically_while_data_flows() {
        let dir = tempfile::tempdir().unwrap();
        let file = std::fs::File::create(dir.path().join("f.part")).unwrap();
        let (synced_tx, mut synced_rx) = mpsc::unbounded_channel();
        let policy = SyncPolicy {
            every: Duration::from_millis(20),
            bytes: 1 << 30,
        };
        let writer = spawn(file, 4, policy, synced_tx);
        writer
            .blocks
            .send(Block {
                segment: 0,
                offset: 0,
                data: Bytes::from_static(b"xyz"),
            })
            .await
            .unwrap();
        // Sans nouveau bloc, la synchronisation périodique publie quand même.
        let report = tokio::time::timeout(Duration::from_secs(5), synced_rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(report.0.get(&0), Some(&3));
        drop(writer.blocks);
        writer.done.await.unwrap().unwrap();
    }
}
