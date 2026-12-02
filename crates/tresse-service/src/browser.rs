//! Serveur du canal local (ADR-0006, T4.2) : reçoit les messages de l'hôte natif et d'une seconde
//! instance, vérifie le pair (Linux : même uid) et la poignée de main HMAC (NEW-10), lit une requête
//! bornée (NEW-08), puis la confie au service. Une connexion = une requête et sa réponse.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tresse_api::{BackendEvent, LinkItem};
use tresse_ipc::{
    BrowserReply, BrowserRequest, CHALLENGE_LEN, Endpoint, HELLO_LEN, IpcError, MAX_LINKS_REQUEST,
    MAX_REPLY, PROOF_LEN, Secret, ServerChallenge, encode_frame, frame_len, secret_path,
};

use crate::{CaptureRequest, ServiceHandle};

/// Délai de la poignée de main (un client honnête répond tout de suite).
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
/// Délai de lecture d'une requête.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Connexions servies en même temps, au plus (les suivantes attendent leur tour).
const MAX_CLIENTS: usize = 16;

/// Ouverture du canal impossible.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    /// Une autre instance de l'application sert déjà le canal (instance unique, UI-08).
    #[error("Tresse tourne déjà")]
    AlreadyRunning,
    /// Dossier du canal créé par un autre compte, ou droits trop larges : refusé.
    #[error("dossier du canal local suspect")]
    UnsafeDirectory,
    /// Protocole (secret local).
    #[error(transparent)]
    Ipc(#[from] IpcError),
    /// Entrée-sortie.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Prépare le canal de l'utilisateur (secret, adresse) et renvoie la tâche qui le sert, à lancer
/// sur l'exécuteur de l'appelant. Bloquant (fichier du secret, socket) : hors d'une tâche.
pub fn serve(
    data_dir: &Path,
    service: ServiceHandle,
) -> Result<impl Future<Output = ()> + Send + use<>, ServeError> {
    let secret = Secret::load_or_create(&secret_path(data_dir))?;
    serve_on(&Endpoint::for_data_dir(data_dir), secret, service)
}

/// Comme [`serve`], sur une adresse et avec un secret donnés (tests).
pub fn serve_on(
    endpoint: &Endpoint,
    secret: Secret,
    service: ServiceHandle,
) -> Result<impl Future<Output = ()> + Send + use<>, ServeError> {
    platform::serve(endpoint, Arc::new(secret), service)
}

/// Sert une connexion ; toute erreur la ferme sans réponse (pair suspect ou parti en route).
async fn handle<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    secret: &Secret,
    service: &ServiceHandle,
) -> Result<(), IpcError> {
    let mut hello = [0_u8; HELLO_LEN];
    within(HANDSHAKE_TIMEOUT, stream.read_exact(&mut hello)).await?;
    let (challenge, answer) = ServerChallenge::answer(secret, &hello)?;
    debug_assert_eq!(answer.len(), CHALLENGE_LEN);
    stream.write_all(&answer).await?;
    let mut proof = [0_u8; PROOF_LEN];
    within(HANDSHAKE_TIMEOUT, stream.read_exact(&mut proof)).await?;
    challenge.verify(secret, &proof)?;
    let mut header = [0_u8; 4];
    within(REQUEST_TIMEOUT, stream.read_exact(&mut header)).await?;
    let mut body = vec![0_u8; frame_len(header, MAX_LINKS_REQUEST)?];
    within(REQUEST_TIMEOUT, stream.read_exact(&mut body)).await?;
    let reply = match BrowserRequest::parse(&body) {
        Ok(request) => {
            if matches!(request, BrowserRequest::Ping) {
                tracing::debug!("canal local : ping");
            } else {
                tracing::info!(
                    demande = request_kind(&request),
                    "canal local : demande reçue"
                );
            }
            dispatch(service, request).await
        }
        Err(error) => {
            tracing::warn!(erreur = %error, "canal local : demande refusée");
            BrowserReply::refused(refusal(&error))
        }
    };
    stream
        .write_all(&encode_frame(&reply.to_json(), MAX_REPLY)?)
        .await?;
    stream.flush().await?;
    Ok(())
}

/// Nature d'une demande, pour les journaux (jamais son contenu).
const fn request_kind(request: &BrowserRequest) -> &'static str {
    match request {
        BrowserRequest::Ping => "ping",
        BrowserRequest::Download(_) => "fichier",
        BrowserRequest::Media(_) => "vidéo",
        BrowserRequest::Prepare(_) => "analyse anticipée",
        BrowserRequest::Links(_) => "liens",
        BrowserRequest::Activate(_) => "seconde instance",
    }
}

/// Connexion fermée avant la réponse : un pair sans le secret est signalé ; une coupure ordinaire
/// reste au niveau de débogage.
fn note_refusal(error: &IpcError) {
    match error {
        IpcError::ImpostorClient | IpcError::UnknownProtocol => {
            tracing::warn!(erreur = %error, "canal local : pair refusé");
        }
        _ => tracing::debug!(erreur = %error, "canal local : connexion interrompue"),
    }
}

async fn within<T>(
    limit: Duration,
    io: impl Future<Output = std::io::Result<T>>,
) -> Result<T, IpcError> {
    tokio::time::timeout(limit, io)
        .await
        .map_err(|_| IpcError::Truncated)?
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::UnexpectedEof {
                IpcError::Truncated
            } else {
                IpcError::Io(error)
            }
        })
}

/// Message pour l'extension, sans détail interne.
fn refusal(error: &IpcError) -> String {
    match error {
        IpcError::UnsafeUrl => "Seules les adresses http et https sont acceptées.".to_owned(),
        IpcError::TooLarge { .. } | IpcError::TooManyLinks(_) | IpcError::FieldTooLong(_) => {
            "Demande trop volumineuse.".to_owned()
        }
        _ => "Demande illisible.".to_owned(),
    }
}

/// Confie la requête au service.
async fn dispatch(service: &ServiceHandle, request: BrowserRequest) -> BrowserReply {
    // Dernier contact affiché dans l'application (une seconde instance ne compte pas).
    if !matches!(request, BrowserRequest::Activate(_)) {
        let _ = service.note_browser(crate::BrowserNote::Contact).await;
    }
    let headers = request.headers();
    let result = match request {
        BrowserRequest::Ping => Ok(()),
        // Analyse anticipée (NEW-09) : sans cookies, résultat gardé pour le clic de l'utilisateur.
        BrowserRequest::Prepare(prepare) => service.prepare(prepare.url).await,
        BrowserRequest::Download(download) => service
            .capture(CaptureRequest {
                url: download.url,
                page_url: headers.referer,
                page_title: None,
                file_name: download.file_name,
                cookie: headers.cookie,
                user_agent: headers.user_agent,
            })
            .await
            .map(|_| ()),
        BrowserRequest::Media(media) => {
            service
                .announce(BackendEvent::MediaRequested {
                    url: media.url,
                    page_title: media.page_title,
                    suggested_name: media.file_name,
                })
                .await
        }
        BrowserRequest::Links(links) => {
            service
                .announce(BackendEvent::LinksRequested {
                    links: links
                        .links
                        .into_iter()
                        .map(|link| LinkItem {
                            url: link.url,
                            text: link.text,
                        })
                        .collect(),
                    page_title: links.page_title,
                })
                .await
        }
        BrowserRequest::Activate(_) => service.announce(BackendEvent::ActivateRequested).await,
    };
    match result {
        Ok(()) => BrowserReply::ok(true),
        Err(error) => BrowserReply::refused(error.message),
    }
}

#[cfg(unix)]
mod platform {
    use std::future::Future;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::sync::Arc;

    use tokio::sync::Semaphore;
    use tresse_ipc::{Endpoint, Secret};

    use super::{MAX_CLIENTS, ServeError, handle, note_refusal};
    use crate::ServiceHandle;

    pub(super) fn serve(
        endpoint: &Endpoint,
        secret: Arc<Secret>,
        service: ServiceHandle,
    ) -> Result<impl Future<Output = ()> + Send + use<>, ServeError> {
        let socket = endpoint.socket().to_path_buf();
        let dir = socket.parent().ok_or(ServeError::UnsafeDirectory)?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let metadata = std::fs::metadata(dir)?;
        let own_uid = std::fs::metadata("/proc/self").map_or(metadata.uid(), |m| m.uid());
        // Le dossier doit être à nous et fermé aux autres comptes.
        if metadata.uid() != own_uid || metadata.permissions().mode() & 0o077 != 0 {
            return Err(ServeError::UnsafeDirectory);
        }
        if socket.exists() {
            // Une instance vivante répond : on ne lui prend pas sa place (UI-08).
            if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
                return Err(ServeError::AlreadyRunning);
            }
            std::fs::remove_file(&socket)?;
        }
        let listener = std::os::unix::net::UnixListener::bind(&socket)?;
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        Ok(async move {
            let Ok(listener) = tokio::net::UnixListener::from_std(listener) else {
                return;
            };
            let slots = Arc::new(Semaphore::new(MAX_CLIENTS));
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                // Pair d'un autre compte : refusé avant tout échange.
                if stream.peer_cred().map(|cred| cred.uid()).ok() != Some(own_uid) {
                    continue;
                }
                let Ok(permit) = Arc::clone(&slots).acquire_owned().await else {
                    return;
                };
                let (secret, service) = (Arc::clone(&secret), service.clone());
                tokio::spawn(async move {
                    // Pair suspect ou parti en route : la connexion se ferme, rien d'autre.
                    if let Err(error) = handle(stream, &secret, &service).await {
                        note_refusal(&error);
                    }
                    drop(permit);
                });
            }
        })
    }
}

#[cfg(windows)]
mod platform {
    use std::future::Future;
    use std::sync::Arc;

    use tokio::net::windows::named_pipe::ServerOptions;
    use tokio::sync::Semaphore;
    use tresse_ipc::{Endpoint, Secret};

    use super::{MAX_CLIENTS, ServeError, handle, note_refusal};
    use crate::ServiceHandle;

    #[expect(
        clippy::unnecessary_wraps,
        reason = "même signature que la version Unix, dont la préparation peut échouer"
    )]
    pub(super) fn serve(
        endpoint: &Endpoint,
        secret: Arc<Secret>,
        service: ServiceHandle,
    ) -> Result<impl Future<Output = ()> + Send + use<>, ServeError> {
        let pipe = endpoint.pipe().to_owned();
        Ok(async move {
            // Première instance du tube : échoue si quelqu'un l'a créé avant (ADR-0006).
            let Ok(mut server) = ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create(&pipe)
            else {
                return;
            };
            let slots = Arc::new(Semaphore::new(MAX_CLIENTS));
            loop {
                if server.connect().await.is_err() {
                    continue;
                }
                let connected = server;
                let Ok(next) = ServerOptions::new()
                    .reject_remote_clients(true)
                    .create(&pipe)
                else {
                    return;
                };
                server = next;
                let Ok(permit) = Arc::clone(&slots).acquire_owned().await else {
                    return;
                };
                let (secret, service) = (Arc::clone(&secret), service.clone());
                tokio::spawn(async move {
                    if let Err(error) = handle(connected, &secret, &service).await {
                        note_refusal(&error);
                    }
                    drop(permit);
                });
            }
        })
    }
}
