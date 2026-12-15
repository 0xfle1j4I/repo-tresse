//! Ce qui exécute un téléchargement : le moteur réel et yt-dlp, ou un faux scripté dans les tests
//! (temps simulé, aucune connexion, aucun programme lancé).

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tresse_core::HttpUrl;
use tresse_core::SpeedLimit;
use tresse_engine::{Engine, EngineError, Finished, Job, RequestContext, Update};
use tresse_media::arguments::{DownloadSpec, PageHeaders};
use tresse_media::info::Analysis;
use tresse_media::install::{InstallProgress, install_missing};
use tresse_media::tools::{Manifest, Platform, ToolsDir, missing, states};
use tresse_media::ytdlp::{self, AnalysisRequest, MediaFailure};

use super::media::{AnalyzeJob, InstallFailure, MediaJob, MediaUpdate, ToolsReport};

/// Intervalle minimal entre deux nouvelles de progression d'une vidéo (yt-dlp écrit bien plus
/// souvent).
const MEDIA_UPDATE_EVERY: Duration = Duration::from_millis(200);

/// Exécuteur de téléchargements.
pub(crate) trait Runner: Send + Sync + 'static {
    /// Télécharge `job` ; `cancel` arrête le transfert, la progression durable étant publiée avant
    /// le retour.
    fn run(
        &self,
        job: Job,
        updates: UnboundedSender<Update>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, EngineError>> + Send + 'static;

    /// Change la limite de vitesse globale, sans attendre (transferts en cours compris).
    fn set_limit(&self, limit: SpeedLimit);

    /// État des outils vidéo ; aucun quand les vidéos ne sont pas prises en charge (ligne de
    /// commande, système sans outils épinglés).
    fn tools(&self) -> Option<ToolsReport>;

    /// Installe les outils vidéo manquants.
    fn install_tools(
        &self,
        progress: UnboundedSender<InstallProgress>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), InstallFailure>> + Send + 'static;

    /// Analyse une page vidéo.
    fn analyze(
        &self,
        job: AnalyzeJob,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Analysis, MediaFailure>> + Send + 'static;

    /// Télécharge une vidéo.
    fn run_media(
        &self,
        job: MediaJob,
        updates: UnboundedSender<MediaUpdate>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, MediaFailure>> + Send + 'static;

    /// Petit document lu en mémoire, `limit` octets au plus (versions publiées, NEW-29).
    fn fetch_document(
        &self,
        url: HttpUrl,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<u8>, EngineError>> + Send + 'static;
}

/// Outils vidéo de l'application : dossier, manifeste compilé, système.
#[derive(Debug)]
pub(crate) struct MediaSetup {
    dir: ToolsDir,
    manifest: Manifest,
    platform: Platform,
    work_dir: PathBuf,
}

impl MediaSetup {
    /// Outils gérés dans `dir` ; aucun pour un système sans outils épinglés.
    pub(crate) fn new(dir: PathBuf) -> Option<Self> {
        let platform = Platform::current()?;
        let manifest = Manifest::builtin().ok()?;
        Some(Self {
            work_dir: dir.join("travail"),
            dir: ToolsDir::new(dir),
            manifest,
            platform,
        })
    }

    fn report(&self) -> ToolsReport {
        ToolsReport {
            states: states(&self.dir, &self.manifest, self.platform),
            installable: missing(&self.dir, &self.manifest, self.platform),
        }
    }
}

/// Exécuteur réel : moteur HTTP pour les fichiers, yt-dlp pour les vidéos.
#[derive(Debug, Clone)]
pub(crate) struct Real {
    engine: Engine,
    media: Option<Arc<MediaSetup>>,
}

impl Real {
    pub(crate) fn new(engine: Engine, media: Option<MediaSetup>) -> Self {
        Self {
            engine,
            media: media.map(Arc::new),
        }
    }
}

impl Runner for Real {
    fn run(
        &self,
        job: Job,
        updates: UnboundedSender<Update>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, EngineError>> + Send + 'static {
        // Le moteur se clone à bas coût (client HTTP et limiteur partagés).
        let engine = self.engine.clone();
        async move { engine.run(job, &updates, &cancel).await }
    }

    fn set_limit(&self, limit: SpeedLimit) {
        self.engine.limiter().set(limit);
    }

    fn fetch_document(
        &self,
        url: HttpUrl,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<u8>, EngineError>> + Send + 'static {
        let engine = self.engine.clone();
        async move {
            let body = engine
                .fetch_document(&RequestContext::new(url), limit)
                .await?;
            Ok(body.to_vec())
        }
    }

    fn tools(&self) -> Option<ToolsReport> {
        self.media.as_ref().map(|media| media.report())
    }

    fn install_tools(
        &self,
        progress: UnboundedSender<InstallProgress>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), InstallFailure>> + Send + 'static {
        let engine = self.engine.clone();
        let media = self.media.clone();
        async move {
            let media = media.ok_or_else(InstallFailure::unsupported)?;
            let report = |step: InstallProgress| {
                let _ = progress.send(step);
            };
            install_missing(
                &engine,
                &media.dir,
                &media.manifest,
                media.platform,
                &report,
                &cancel,
            )
            .await
            .map_err(|error| InstallFailure::from_install(&error))
        }
    }

    fn analyze(
        &self,
        job: AnalyzeJob,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Analysis, MediaFailure>> + Send + 'static {
        let media = self.media.clone();
        async move {
            let media = media.ok_or_else(super::media::tools_missing)?;
            let tools = media
                .report()
                .paths()
                .ok_or_else(super::media::tools_missing)?;
            let headers = PageHeaders::default();
            let mut request = AnalysisRequest::new(&job.url, job.scope, &headers, job.cookies);
            request.timeout = job.timeout;
            ytdlp::analyze(&tools, &media.work_dir, &request, &cancel).await
        }
    }

    fn run_media(
        &self,
        job: MediaJob,
        updates: UnboundedSender<MediaUpdate>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<Finished, MediaFailure>> + Send + 'static {
        let media = self.media.clone();
        async move {
            let media = media.ok_or_else(super::media::tools_missing)?;
            let tools = media
                .report()
                .paths()
                .ok_or_else(super::media::tools_missing)?;
            let headers = PageHeaders::new(job.referer.clone(), job.user_agent.as_deref());
            let spec = DownloadSpec {
                id: job.id,
                url: &job.url,
                save_dir: job.save_dir.as_path(),
                temp_dir: job.temp_dir.as_ref().map(tresse_core::SaveDir::as_path),
                options: &job.options,
                connections: job.connections,
                speed_limit: job.speed_limit,
                headers: &headers,
                cookies: job.cookies,
                origin: job.origin,
            };
            let mut last: Option<(Instant, MediaUpdate)> = None;
            let on_progress = |progress: &tresse_media::progress::MediaProgress| {
                let update = MediaUpdate::from_progress(progress);
                let now = Instant::now();
                // Toujours transmis : un changement d'étape ou le premier compteur ; sinon au
                // plus toutes les 200 ms.
                let due = last.as_ref().is_none_or(|(at, previous)| {
                    previous.phase != update.phase
                        || previous.started != update.started
                        || now.duration_since(*at) >= MEDIA_UPDATE_EVERY
                });
                if due {
                    let _ = updates.send(update.clone());
                    last = Some((now, update));
                }
            };
            let referer = job.referer.clone();
            ytdlp::download(
                &tools,
                &media.work_dir,
                &spec,
                referer.as_ref(),
                on_progress,
                &cancel,
            )
            .await
        }
    }
}
