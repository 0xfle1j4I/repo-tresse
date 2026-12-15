//! Orchestration d'un téléchargement (`docs/03-methodologie.md`, 3.7) : sonde, plan, connexions
//! parallèles, écrivain, fin.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tresse_core::{
    ByteCount, ConnectionCount, DownloadId, FileName, RangeSupport, SaveDir, SegmentPlan,
    SpeedLimit,
};

use crate::EngineError;
use crate::client::{ClientConfig, Http, RequestContext, same_origin};
use crate::finish;
use crate::limiter::Limiter;
use crate::probe::{self, RemoteFile};
use crate::writer::{self, Block, SyncPolicy, Synced};

/// Réglages du moteur (les tests les raccourcissent).
#[derive(Debug, Clone, Copy)]
pub struct EngineOptions {
    /// Première attente avant de relancer une connexion (doublée ensuite, 12 fois au plus).
    pub retry_base: Duration,
    /// Échecs consécutifs sans progrès d'une connexion avant d'abandonner (8, comme IDM-REA).
    pub max_failures: u32,
    /// Rythme de synchronisation de l'écrivain.
    pub sync: SyncPolicy,
    /// Blocs en attente d'écriture au plus (contre-pression).
    pub queue: usize,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            retry_base: Duration::from_secs(1),
            max_failures: 8,
            sync: SyncPolicy {
                every: Duration::from_secs(2),
                // 256 Mio (PERF-01/02, 2026-12-15) : moins de `sync_data` coûteux sur btrfs
                // chiffré ; au pire 256 Mio à recevoir de nouveau après une panne.
                bytes: 256 * 1024 * 1024,
            },
            // 4 blocs par téléchargement (PERF-03, 2026-12-15) : 3 x 8 connexions passent de 175 à
            // 59 Mio, débit inchangé (`docs/perf.md`).
            queue: 4,
        }
    }
}

/// Fichier partiel disparu, mais fichier final présent à côté, de la taille prévue : le transfert
/// s'était terminé (renommé) juste avant un arrêt brutal, sans avoir pu être enregistré comme tel.
/// Le nom final se lit dans celui du fichier partiel (`<nom>.<16 caractères>.part`). Heuristique
/// assumée : un autre fichier du même nom et de la même taille, déjà là, serait pris pour lui ; rien
/// n'est alors écrasé ni retéléchargé.
fn finished_before_crash(resume: &Resume) -> Option<Finished> {
    if resume.partial_file.exists() {
        return None;
    }
    let plan = resume.plan.as_ref()?;
    let stem = resume
        .partial_file
        .file_name()?
        .to_str()?
        .strip_suffix(".part")?;
    let (name, id) = stem.rsplit_once('.')?;
    if id.len() != 16 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let file_name = FileName::new(name).ok()?;
    let path = resume.partial_file.with_file_name(file_name.as_str());
    let metadata = std::fs::metadata(&path)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    (metadata.len() == plan.total().get()).then(|| Finished {
        path,
        file_name,
        size: plan.total(),
    })
}

/// Rythme de la progression en direct.
const LIVE_EVERY: Duration = Duration::from_millis(250);

/// Reprise d'un téléchargement déjà commencé.
#[derive(Debug, Clone)]
pub struct Resume {
    /// Plan enregistré (taille connue, plages acceptées).
    pub plan: Option<SegmentPlan>,
    /// Octets reçus sans plan.
    pub received: ByteCount,
    /// Validateur du fichier au moment de la sonde précédente.
    pub validator: Option<String>,
    /// Fichier partiel.
    pub partial_file: PathBuf,
}

/// Téléchargement à faire.
#[derive(Debug, Clone)]
pub struct Job {
    /// Identifiant (nomme le fichier partiel).
    pub id: DownloadId,
    /// Adresse et en-têtes.
    pub request: RequestContext,
    /// Dossier du fichier final (créé au besoin).
    pub save_dir: SaveDir,
    /// Dossier de travail du fichier partiel (ADR-0017 : dossier de l'application, la destination
    /// ne voit que le fichier terminé) ; aucun : à côté du fichier final.
    pub work_dir: Option<SaveDir>,
    /// Nom choisi ; sinon celui du serveur ou de l'adresse.
    pub file_name: Option<FileName>,
    /// Connexions.
    pub connections: ConnectionCount,
    /// Reprise.
    pub resume: Option<Resume>,
    /// Adresse d'origine notée sur le fichier terminé (NEW-07).
    pub origin: finish::OriginNote,
}

impl Job {
    /// Dossier du fichier partiel : celui de travail, sinon celui du fichier final.
    pub fn work_path(&self) -> &Path {
        self.work_dir.as_ref().unwrap_or(&self.save_dir).as_path()
    }
}

/// Nouvelles d'un téléchargement en cours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// Sonde faite : le fichier est connu.
    Started {
        /// Fichier distant.
        remote: RemoteFile,
        /// Nom retenu (avant réservation du nom final).
        file_name: FileName,
        /// Fichier partiel.
        partial_file: PathBuf,
    },
    /// Octets reçus en direct (pas encore forcément sur le disque) : affichage et vitesse
    /// seulement, jamais enregistrés (toutes les 250 ms au plus).
    Live {
        /// Octets reçus depuis le début du fichier.
        received: ByteCount,
    },
    /// Progression durable (synchronisée sur le disque).
    Progress {
        /// Plan, si la taille est connue et les plages acceptées.
        plan: Option<SegmentPlan>,
        /// Octets reçus sans plan.
        received: ByteCount,
    },
}

/// Téléchargement terminé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// Fichier final.
    pub path: PathBuf,
    /// Nom final (numéroté si le nom était pris).
    pub file_name: FileName,
    /// Taille.
    pub size: ByteCount,
}

/// Moteur : client HTTP, limiteur global, réglages.
#[derive(Debug, Clone)]
pub struct Engine {
    http: Http,
    limiter: Limiter,
    options: EngineOptions,
}

impl Engine {
    /// Moteur prêt.
    pub fn new(
        config: &ClientConfig,
        limit: SpeedLimit,
        options: EngineOptions,
    ) -> Result<Self, EngineError> {
        Ok(Self {
            http: Http::new(config)?,
            limiter: Limiter::new(limit),
            options,
        })
    }

    /// Limiteur global (pour changer la limite).
    pub fn limiter(&self) -> &Limiter {
        &self.limiter
    }

    /// Sonde seule (classement d'un lien, fenêtre de capture).
    pub async fn probe(&self, request: &RequestContext) -> Result<RemoteFile, EngineError> {
        probe::probe(&self.http, request).await
    }

    /// Petit document lu en mémoire (liste des versions publiées, NEW-29) : réponse 200 exigée,
    /// `limit` octets au plus (au-delà, `TooLarge` sans lire la suite). Même client que les
    /// téléchargements : proxy et agent de Tresse, TLS vérifié.
    pub async fn fetch_document(
        &self,
        request: &RequestContext,
        limit: usize,
    ) -> Result<bytes::Bytes, EngineError> {
        let mut fetched = self.http.get(request, &HeaderMap::new()).await?;
        let status = fetched.response.status();
        if status != StatusCode::OK {
            return Err(EngineError::Http {
                status: status.as_u16(),
            });
        }
        let mut body = Vec::new();
        while let Some(chunk) = fetched
            .response
            .chunk()
            .await
            .map_err(EngineError::Network)?
        {
            if body.len().saturating_add(chunk.len()) > limit {
                return Err(EngineError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body.into())
    }

    /// Télécharge ; `cancel` met en pause (la progression durable est publiée avant le retour).
    pub async fn run(
        &self,
        job: Job,
        updates: &mpsc::UnboundedSender<Update>,
        cancel: &CancellationToken,
    ) -> Result<Finished, EngineError> {
        if let Some(finished) = job.resume.as_ref().and_then(finished_before_crash) {
            return Ok(finished);
        }
        let remote = tokio::select! {
            () = cancel.cancelled() => return Err(EngineError::Cancelled),
            remote = probe::probe(&self.http, &job.request) => remote?,
        };
        // Fichier partiel disparu : rien à reprendre, tout repart du début.
        let mut resume = job.resume.clone().filter(|r| r.partial_file.is_file());
        if let Some(previous) = &resume {
            let changed = matches!(
                (&previous.validator, &remote.validator),
                (Some(old), Some(new)) if old != new
            );
            if changed {
                // Fichier changé sur le serveur : même fichier partiel, tout depuis le début.
                resume = Some(Resume {
                    plan: None,
                    received: ByteCount::ZERO,
                    ..previous.clone()
                });
            } else if remote.ranges == RangeSupport::Unsupported && previous.plan.is_some() {
                // Le serveur acceptait les plages : refus momentané, la progression est gardée.
                return Err(EngineError::ResumeRefused);
            }
        }
        let file_name = job
            .file_name
            .clone()
            .or_else(|| remote.file_name.clone())
            .unwrap_or_else(|| FileName::sanitize(FileName::FALLBACK));
        let partial = resume.as_ref().map_or_else(
            || finish::partial_path(job.work_path(), &file_name, job.id),
            |r| r.partial_file.clone(),
        );
        // Plus personne pour lire : le service est parti, le téléchargement continue quand même.
        let _ = updates.send(Update::Started {
            remote: remote.clone(),
            file_name: file_name.clone(),
            partial_file: partial.clone(),
        });
        // Les cookies ne suivent l'adresse finale que si elle garde l'origine de la demande.
        let mut request = job.request.clone();
        if !same_origin(job.request.url.as_url(), remote.url.as_url()) {
            request.cookie = None;
            request.authorization = None;
        }
        request.url = remote.url.clone();
        let target = Target {
            job: &job,
            remote: &remote,
            request,
            file_name,
            partial,
        };
        match (remote.size, remote.ranges) {
            (Some(total), RangeSupport::Supported) => {
                let plan = resume
                    .and_then(|r| r.plan)
                    .filter(|plan| plan.total() == total);
                self.segmented(target, total, plan, updates, cancel).await
            }
            (size, _) => self.single(target, size, updates, cancel).await,
        }
    }

    async fn segmented(
        &self,
        target: Target<'_>,
        total: ByteCount,
        resumed: Option<SegmentPlan>,
        updates: &mpsc::UnboundedSender<Update>,
        cancel: &CancellationToken,
    ) -> Result<Finished, EngineError> {
        let resuming = resumed.is_some();
        let plan = match resumed {
            Some(plan) => plan,
            None => SegmentPlan::initial(total, target.job.connections, RangeSupport::Supported)
                .map_err(|_| EngineError::UnexpectedRange)?,
        };
        let remaining = total.get().saturating_sub(plan.downloaded().get());
        let file = prepare(&target, Some(total.get()), resuming, remaining).await?;
        let (synced_tx, mut synced_rx) = mpsc::unbounded_channel();
        let writer = writer::spawn(file, self.options.queue, self.options.sync, synced_tx);
        let scheduler = Arc::new(Mutex::new(Scheduler::new(plan)));
        let child = cancel.child_token();
        let context = Arc::new(Worker {
            http: self.http.clone(),
            limiter: self.limiter.clone(),
            request: target.request.clone(),
            validator: target.remote.validator.clone(),
            html_file: target.remote.html,
            blocks: writer.blocks,
            scheduler: Arc::clone(&scheduler),
            options: self.options,
        });
        let mut workers = JoinSet::new();
        for _ in 0..target.job.connections.get() {
            let context = Arc::clone(&context);
            let cancel = child.clone();
            workers.spawn(async move { work(&context, &cancel).await });
        }
        // Les connexions gardent seules l'entrée de l'écrivain : quand elles ont fini, il finit.
        drop(context);
        let mut failure = None;
        let mut ticker = tokio::time::interval(LIVE_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                Some(report) = synced_rx.recv() => publish(&scheduler, &report, updates)?,
                _ = ticker.tick() => {
                    let received = lock(&scheduler).live_received();
                    let _ = updates.send(Update::Live { received });
                }
                joined = workers.join_next() => match joined {
                    None => break,
                    Some(Ok(Ok(()))) => {}
                    Some(Ok(Err(error))) => {
                        if failure.is_none() {
                            failure = Some(error);
                        }
                        child.cancel();
                    }
                    Some(Err(_)) => {
                        failure.get_or_insert(EngineError::NoProgress);
                        child.cancel();
                    }
                },
            }
        }
        let file = writer.done.await.map_err(|_| EngineError::NoProgress)??;
        while let Ok(report) = synced_rx.try_recv() {
            publish(&scheduler, &report, updates)?;
        }
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        if let Some(error) = failure {
            return Err(error);
        }
        if !lock(&scheduler).plan.is_complete() {
            return Err(EngineError::NoProgress);
        }
        complete(target, file, total).await
    }

    /// Une seule connexion : plages refusées ou taille inconnue (ENG-02, ENG-03). Sans plage, une
    /// reprise repart forcément du début.
    async fn single(
        &self,
        target: Target<'_>,
        size: Option<ByteCount>,
        updates: &mpsc::UnboundedSender<Update>,
        cancel: &CancellationToken,
    ) -> Result<Finished, EngineError> {
        let file = prepare(
            &target,
            size.map(ByteCount::get),
            false,
            size.map_or(0, ByteCount::get),
        )
        .await?;
        let (synced_tx, mut synced_rx) = mpsc::unbounded_channel();
        let writer::Writer { blocks, done } =
            writer::spawn(file, self.options.queue, self.options.sync, synced_tx);
        let transfer = async {
            // L'entrée de l'écrivain appartient au transfert : fermée dès qu'il se termine.
            let blocks = blocks;
            let fetched = self.http.get(&target.request, &HeaderMap::new()).await?;
            let mut response = fetched.response;
            if response.status() != StatusCode::OK {
                return Err(EngineError::Http {
                    status: response.status().as_u16(),
                });
            }
            if probe::is_html(response.headers()) && !target.remote.html {
                return Err(EngineError::ExpiredLink);
            }
            let mut offset = 0_u64;
            let mut last_live = tokio::time::Instant::now();
            while let Some(chunk) = response.chunk().await.map_err(EngineError::Network)? {
                let len = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
                if last_live.elapsed() >= LIVE_EVERY {
                    last_live = tokio::time::Instant::now();
                    let _ = updates.send(Update::Live {
                        received: ByteCount::new(offset),
                    });
                }
                self.limiter.take(len).await;
                blocks
                    .send(Block {
                        segment: 0,
                        offset,
                        data: chunk,
                    })
                    .await
                    .map_err(|_| EngineError::NoProgress)?;
                offset += len;
            }
            Ok(offset)
        };
        let mut received = ByteCount::ZERO;
        let result = tokio::select! {
            () = cancel.cancelled() => Err(EngineError::Cancelled),
            result = transfer => result,
        };
        let file = done.await.map_err(|_| EngineError::NoProgress)??;
        while let Ok(report) = synced_rx.try_recv() {
            received = received
                .checked_add(ByteCount::new(report.0.values().sum()))
                .unwrap_or(received);
        }
        let _ = updates.send(Update::Progress {
            plan: None,
            received,
        });
        let length = result?;
        if size.is_some_and(|size| size.get() != length) {
            // Connexion fermée avant la fin annoncée.
            return Err(EngineError::Stalled);
        }
        file.set_len(length).map_err(EngineError::from_io)?;
        complete(target, file, ByteCount::new(length)).await
    }
}

/// Ce qui est fixé après la sonde.
struct Target<'a> {
    job: &'a Job,
    remote: &'a RemoteFile,
    request: RequestContext,
    file_name: FileName,
    partial: PathBuf,
}

/// Dossier, espace libre, fichier partiel (fil bloquant : préallocation possiblement lente).
async fn prepare(
    target: &Target<'_>,
    size: Option<u64>,
    resuming: bool,
    remaining: u64,
) -> Result<std::fs::File, EngineError> {
    let dir = target.job.save_dir.as_path().to_path_buf();
    let work = target
        .partial
        .parent()
        .map_or_else(|| dir.clone(), Path::to_path_buf);
    let partial = target.partial.clone();
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir).map_err(EngineError::from_io)?;
        std::fs::create_dir_all(&work).map_err(EngineError::from_io)?;
        finish::ensure_space(&work, remaining)?;
        // Dossier de travail sur un autre disque : le fichier entier y sera copié à la fin.
        if !finish::same_volume(&work, &dir) {
            finish::ensure_space(&dir, size.unwrap_or(remaining))?;
        }
        finish::open_partial(&partial, size, resuming)
    })
    .await
    .map_err(|_| EngineError::NoProgress)?
}

/// Fin : `sync_all`, réservation du nom, renommage, Mark-of-the-Web.
async fn complete(
    target: Target<'_>,
    file: std::fs::File,
    size: ByteCount,
) -> Result<Finished, EngineError> {
    let dir = target.job.save_dir.as_path().to_path_buf();
    let partial = target.partial;
    let name = target.file_name;
    let url = target.remote.url.clone();
    let referer = target.job.request.referer.clone();
    let note = target.job.origin;
    tokio::task::spawn_blocking(move || {
        file.sync_all().map_err(EngineError::from_io)?;
        drop(file);
        // Marqué avant de porter son nom final : la marque suit le renommage (ADR-0015).
        finish::mark_of_the_web(&partial, &url, referer.as_ref(), note);
        let (path, file_name) = finish::reserve_name(&dir, &name)?;
        if finish::finalize(&partial, &path)? == finish::Placed::Copied {
            finish::mark_of_the_web(&path, &url, referer.as_ref(), note);
        }
        Ok(Finished {
            path,
            file_name,
            size,
        })
    })
    .await
    .map_err(|_| EngineError::NoProgress)?
}

fn lock(scheduler: &Mutex<Scheduler>) -> MutexGuard<'_, Scheduler> {
    scheduler.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Applique une progression durable au plan et la publie.
fn publish(
    scheduler: &Mutex<Scheduler>,
    report: &Synced,
    updates: &mpsc::UnboundedSender<Update>,
) -> Result<(), EngineError> {
    let plan = {
        let mut scheduler = lock(scheduler);
        for (&start, &bytes) in &report.0 {
            let index = scheduler
                .plan
                .index_of(start)
                .ok_or(EngineError::NoProgress)?;
            scheduler
                .plan
                .record(index, ByteCount::new(bytes))
                .map_err(|_| EngineError::NoProgress)?;
        }
        scheduler.plan.clone()
    };
    let _ = updates.send(Update::Progress {
        plan: Some(plan),
        received: ByteCount::ZERO,
    });
    Ok(())
}

/// Plan durable et positions réellement reçues, partagés par les connexions.
#[derive(Debug)]
struct Scheduler {
    plan: SegmentPlan,
    /// Par début de segment : position du prochain octet reçu, et connexion attachée.
    live: HashMap<u64, Live>,
}

#[derive(Debug, Clone, Copy)]
struct Live {
    position: u64,
    active: bool,
}

impl Scheduler {
    fn new(plan: SegmentPlan) -> Self {
        let live = plan
            .segments()
            .iter()
            .map(|s| {
                (
                    s.range().start(),
                    Live {
                        position: s.position(),
                        active: false,
                    },
                )
            })
            .collect();
        Self { plan, live }
    }

    fn end(&self, start: u64) -> Option<u64> {
        let index = self.plan.index_of(start)?;
        self.plan
            .segments()
            .get(index)
            .map(|s| s.range().end_inclusive())
    }

    /// Premier segment libre et incomplet ; sinon la seconde moitié du reste du segment actif le
    /// plus long (ENG-06), coupé à partir de la position réellement reçue.
    fn acquire(&mut self) -> Option<u64> {
        let free = self.plan.segments().iter().find_map(|segment| {
            let start = segment.range().start();
            let live = self.live.get(&start)?;
            (!live.active && live.position <= segment.range().end_inclusive()).then_some(start)
        });
        if let Some(start) = free {
            if let Some(live) = self.live.get_mut(&start) {
                live.active = true;
            }
            return Some(start);
        }
        let (index, at) = self
            .plan
            .segments()
            .iter()
            .enumerate()
            .filter_map(|(index, segment)| {
                let live = self.live.get(&segment.range().start())?;
                let end = segment.range().end_inclusive();
                let remaining = (end + 1).saturating_sub(live.position);
                (live.active && remaining >= 2 * SegmentPlan::MIN_SPLIT_SIZE).then_some((
                    index,
                    remaining,
                    live.position,
                ))
            })
            .max_by_key(|&(_, remaining, _)| remaining)
            .map(|(index, remaining, position)| (index, position + remaining / 2))?;
        self.plan.split_at(index, at).ok()?;
        self.live.insert(
            at,
            Live {
                position: at,
                active: true,
            },
        );
        Some(at)
    }

    /// Octets reçus en direct, tous segments confondus.
    fn live_received(&self) -> ByteCount {
        let total = self
            .plan
            .segments()
            .iter()
            .filter_map(|s| {
                let start = s.range().start();
                Some(self.live.get(&start)?.position.saturating_sub(start))
            })
            .fold(0_u64, u64::saturating_add);
        ByteCount::new(total)
    }

    fn release(&mut self, start: u64) {
        if let Some(live) = self.live.get_mut(&start) {
            live.active = false;
        }
    }

    /// Position reçue et fin actuelle d'un segment.
    fn bounds(&self, start: u64) -> Option<(u64, u64)> {
        Some((self.live.get(&start)?.position, self.end(start)?))
    }

    /// Réserve `len` octets reçus : renvoie la position et la part qui reste dans le segment (la
    /// fin a pu reculer depuis la requête).
    fn claim(&mut self, start: u64, len: u64) -> Option<(u64, u64)> {
        let end = self.end(start)?;
        let live = self.live.get_mut(&start)?;
        let allowed = len.min((end + 1).saturating_sub(live.position));
        let offset = live.position;
        live.position += allowed;
        Some((offset, allowed))
    }

    /// La connexion du segment `start` s'efface si une autre est active : elle libère alors son
    /// segment dans le même verrou. Deux connexions refusées au même moment ne peuvent donc pas
    /// s'effacer chacune devant l'autre et laisser le téléchargement sans personne.
    fn yield_to_others(&mut self, start: u64) -> bool {
        let others = self
            .live
            .iter()
            .any(|(&other, live)| other != start && live.active);
        if others {
            self.release(start);
        }
        others
    }
}

/// Ce que partagent les connexions d'un téléchargement.
struct Worker {
    http: Http,
    limiter: Limiter,
    request: RequestContext,
    validator: Option<String>,
    /// Le fichier est une page HTML voulue : une réponse HTML n'est alors pas une page d'erreur.
    html_file: bool,
    blocks: mpsc::Sender<Block>,
    scheduler: Arc<Mutex<Scheduler>>,
    options: EngineOptions,
}

/// Fin du travail d'une connexion sur un segment.
enum Stop {
    /// Pause demandée.
    Cancelled,
    /// Cette connexion abandonne seule ; les autres continuent (REL-01).
    GiveUp,
    /// Erreur qui arrête tout le téléchargement.
    Fatal(EngineError),
}

/// Une connexion : prend des segments jusqu'à ce qu'il n'y en ait plus.
async fn work(context: &Worker, cancel: &CancellationToken) -> Result<(), EngineError> {
    loop {
        let Some(start) = lock(&context.scheduler).acquire() else {
            return Ok(());
        };
        let outcome = transfer(context, start, cancel).await;
        // Après `GiveUp`, le segment est déjà libéré et peut-être repris par une autre connexion.
        if !matches!(outcome, Err(Stop::GiveUp)) {
            lock(&context.scheduler).release(start);
        }
        match outcome {
            Ok(()) => {}
            Err(Stop::Cancelled | Stop::GiveUp) => return Ok(()),
            Err(Stop::Fatal(error)) => return Err(error),
        }
    }
}

/// Télécharge un segment jusqu'à sa fin (qui peut reculer), avec reprises (ENG-04).
async fn transfer(context: &Worker, start: u64, cancel: &CancellationToken) -> Result<(), Stop> {
    let mut failures = 0_u32;
    loop {
        let (position, end) = lock(&context.scheduler)
            .bounds(start)
            .ok_or(Stop::Fatal(EngineError::NoProgress))?;
        if position > end {
            return Ok(());
        }
        let mut progressed = false;
        match stream_range(context, start, (position, end), cancel, &mut progressed).await {
            Ok(()) => {}
            Err(Attempt::Stop(stop)) => return Err(stop),
            Err(Attempt::Retry(error)) => {
                if progressed {
                    failures = 0;
                }
                failures += 1;
                if failures >= context.options.max_failures {
                    return if lock(&context.scheduler).yield_to_others(start) {
                        Err(Stop::GiveUp)
                    } else {
                        Err(Stop::Fatal(error))
                    };
                }
                let exponent = (failures - 1).min(10);
                let wait = context
                    .options
                    .retry_base
                    .saturating_mul(1 << exponent)
                    .min(context.options.retry_base.saturating_mul(12));
                tokio::select! {
                    () = cancel.cancelled() => return Err(Stop::Cancelled),
                    () = tokio::time::sleep(wait) => {}
                }
            }
            Err(Attempt::Refused(error)) => {
                // Serveur qui limite les connexions : celle-ci s'arrête si d'autres avancent.
                if lock(&context.scheduler).yield_to_others(start) {
                    return Err(Stop::GiveUp);
                }
                failures += 1;
                if failures >= context.options.max_failures {
                    return Err(Stop::Fatal(error));
                }
                let wait = context
                    .options
                    .retry_base
                    .saturating_mul(1 << (failures - 1).min(10));
                tokio::select! {
                    () = cancel.cancelled() => return Err(Stop::Cancelled),
                    () = tokio::time::sleep(wait) => {}
                }
            }
        }
    }
}

/// Résultat d'une tentative sur un segment.
enum Attempt {
    /// Arrêt de la connexion ou du téléchargement.
    Stop(Stop),
    /// Coupure ou silence : réessayer.
    Retry(EngineError),
    /// Connexion refusée (429, 503) : réessayer seulement si personne d'autre n'avance.
    Refused(EngineError),
}

/// Une requête de plage et la lecture de sa réponse.
async fn stream_range(
    context: &Worker,
    start: u64,
    (position, end): (u64, u64),
    cancel: &CancellationToken,
    progressed: &mut bool,
) -> Result<(), Attempt> {
    let mut headers = HeaderMap::new();
    if let Ok(range) = HeaderValue::from_str(&format!("bytes={position}-{end}")) {
        headers.insert(header::RANGE, range);
    }
    if let Some(value) = context
        .validator
        .as_deref()
        .and_then(|v| HeaderValue::from_str(v).ok())
    {
        headers.insert(header::IF_RANGE, value);
    }
    let fetched = tokio::select! {
        () = cancel.cancelled() => return Err(Attempt::Stop(Stop::Cancelled)),
        fetched = context.http.get(&context.request, &headers) => fetched,
    };
    let mut response = match fetched {
        Ok(fetched) => fetched.response,
        Err(error @ EngineError::Network(_)) => return Err(Attempt::Retry(error)),
        Err(error) => return Err(Attempt::Stop(Stop::Fatal(error))),
    };
    let status = response.status();
    // Page web à la place du fichier après un début réussi : lien expiré (REL-03).
    if !context.html_file && probe::is_html(response.headers()) {
        return Err(Attempt::Stop(Stop::Fatal(EngineError::ExpiredLink)));
    }
    if status == StatusCode::OK {
        // 200 malgré If-Range : le fichier a changé (NEW-03) ; sans validateur : plage ignorée.
        let error = if context.validator.is_some() {
            EngineError::FileChanged
        } else {
            EngineError::UnexpectedRange
        };
        return Err(Attempt::Stop(Stop::Fatal(error)));
    }
    if status != StatusCode::PARTIAL_CONTENT {
        let error = EngineError::Http {
            status: status.as_u16(),
        };
        return Err(match status.as_u16() {
            429 | 503 => Attempt::Refused(error),
            500..=599 => Attempt::Retry(error),
            _ => Attempt::Stop(Stop::Fatal(error)),
        });
    }
    if probe::content_range_start(response.headers()) != Some(position) {
        return Err(Attempt::Stop(Stop::Fatal(EngineError::UnexpectedRange)));
    }
    loop {
        let chunk = tokio::select! {
            () = cancel.cancelled() => return Err(Attempt::Stop(Stop::Cancelled)),
            chunk = response.chunk() => chunk,
        };
        let data = match chunk {
            Ok(Some(data)) => data,
            Ok(None) => break,
            Err(error) => return Err(Attempt::Retry(EngineError::Network(error))),
        };
        let len = u64::try_from(data.len()).unwrap_or(u64::MAX);
        let (offset, allowed) = lock(&context.scheduler)
            .claim(start, len)
            .ok_or(Attempt::Stop(Stop::Fatal(EngineError::NoProgress)))?;
        if allowed == 0 {
            // Segment raccourci par un découpage : sa fin est atteinte.
            return Ok(());
        }
        context.limiter.take(allowed).await;
        let piece = data.slice(..usize::try_from(allowed).unwrap_or(data.len()));
        context
            .blocks
            .send(Block {
                segment: start,
                offset,
                data: piece,
            })
            .await
            // L'écrivain s'est arrêté sur une erreur : elle sera rendue par lui.
            .map_err(|_| Attempt::Stop(Stop::Cancelled))?;
        *progressed = true;
        if allowed < len {
            return Ok(());
        }
    }
    let (position, end) = lock(&context.scheduler)
        .bounds(start)
        .ok_or(Attempt::Stop(Stop::Fatal(EngineError::NoProgress)))?;
    if position > end {
        Ok(())
    } else {
        // Réponse terminée avant la fin du segment : connexion coupée.
        Err(Attempt::Retry(EngineError::Stalled))
    }
}

#[cfg(test)]
mod tests {
    use tresse_core::{ByteCount, ByteRange, Segment, SegmentPlan};

    use super::{Resume, Scheduler, finished_before_crash};

    const MIN: u64 = SegmentPlan::MIN_SPLIT_SIZE;

    /// Un seul segment `[0, total - 1]`, aucune connexion.
    fn scheduler(total: u64) -> Scheduler {
        let range = ByteRange::new(0, total - 1).unwrap();
        Scheduler::new(SegmentPlan::new(ByteCount::new(total), vec![Segment::new(range)]).unwrap())
    }

    #[test]
    fn a_file_finished_just_before_a_crash_is_recognised_by_its_partial_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("fichier.zip"), [7_u8; 100]).unwrap();
        let resume = |partial: &str| Resume {
            plan: Some(
                SegmentPlan::new(
                    ByteCount::new(100),
                    vec![Segment::new(ByteRange::new(0, 99).unwrap())],
                )
                .unwrap(),
            ),
            received: ByteCount::ZERO,
            validator: None,
            partial_file: dir.path().join(partial),
        };
        let found = finished_before_crash(&resume("fichier.zip.0123456789abcdef.part")).unwrap();
        assert_eq!(found.path, dir.path().join("fichier.zip"));
        assert_eq!(found.size, ByteCount::new(100));
        // Identifiant de 16 caractères non hexadécimaux, ou hexadécimal d'une autre longueur.
        for partial in [
            "fichier.zip.0123456789abcdeg.part",
            "fichier.zip.0123456789abcde.part",
            "fichier.zip.part",
        ] {
            assert!(
                finished_before_crash(&resume(partial)).is_none(),
                "{partial}"
            );
        }
    }

    #[test]
    fn a_free_segment_is_taken_before_the_active_one_is_split_in_half() {
        let mut scheduler = scheduler(4 * MIN);
        assert_eq!(scheduler.acquire(), Some(0));
        // Le seul segment est pris : sa seconde moitié part sur une nouvelle connexion.
        assert_eq!(scheduler.acquire(), Some(2 * MIN));
        assert_eq!(scheduler.end(0), Some(2 * MIN - 1));
        assert_eq!(scheduler.end(2 * MIN), Some(4 * MIN - 1));
    }

    #[test]
    fn the_split_starts_from_what_was_really_received() {
        let mut scheduler = scheduler(6 * MIN);
        assert_eq!(scheduler.acquire(), Some(0));
        assert_eq!(scheduler.claim(0, 2 * MIN), Some((0, 2 * MIN)));
        assert_eq!(scheduler.live_received(), ByteCount::new(2 * MIN));
        // Reste 4 MIN après la position reçue : coupé en son milieu.
        assert_eq!(scheduler.acquire(), Some(4 * MIN));
    }

    #[test]
    fn only_an_active_remainder_of_at_least_twice_the_minimum_is_split() {
        // Reste d'exactement 2 MIN : coupé.
        let mut exact = scheduler(2 * MIN + 1);
        assert_eq!(exact.acquire(), Some(0));
        assert_eq!(exact.claim(0, 1), Some((0, 1)));
        assert_eq!(exact.acquire(), Some(1 + MIN));
        // Reste de 2 MIN - 1 : trop petit, même si la connexion est active.
        let mut short = scheduler(2 * MIN);
        assert_eq!(short.acquire(), Some(0));
        assert_eq!(short.claim(0, 1), Some((0, 1)));
        assert_eq!(short.acquire(), None);
        // Segment libéré et terminé : plus rien à prendre.
        let mut done = scheduler(2 * MIN);
        assert_eq!(done.acquire(), Some(0));
        assert_eq!(done.claim(0, 2 * MIN), Some((0, 2 * MIN)));
        done.release(0);
        assert_eq!(done.acquire(), None);
    }

    #[test]
    fn two_refused_connections_never_both_yield_to_each_other() {
        let mut scheduler = scheduler(4 * MIN);
        assert_eq!(scheduler.acquire(), Some(0));
        assert_eq!(scheduler.acquire(), Some(2 * MIN));
        // Les deux sont refusées en même temps : la première s'efface et libère son segment...
        assert!(scheduler.yield_to_others(0));
        // ... la seconde, seule active, continue au lieu de s'effacer à son tour.
        assert!(!scheduler.yield_to_others(2 * MIN));
        // Le segment abandonné est libre pour la prochaine connexion.
        assert_eq!(scheduler.acquire(), Some(0));
    }
}
