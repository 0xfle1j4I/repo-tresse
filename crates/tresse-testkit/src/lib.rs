//! Outils de test partagés (dev-dependency seulement).
//!
//! Faux serveur HTTP programmable (T2.0) : sur 127.0.0.1, port libre ; chaque chemin sert un fichier
//! dont le comportement se règle (plages, taille connue ou non, validateurs, nom, coupure, silence,
//! lenteur, 429 / 503, plage ignorée, `Content-Range` faux, limite de connexions, contenu qui change,
//! page HTML d'erreur) ou une redirection. Le serveur journalise les requêtes et compte les
//! connexions TCP acceptées.
//!
//! Aucune crate de production ne dépend de celle-ci en dépendance normale
//! (`cargo xtask check-layers`).

pub mod fake_ytdlp;

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::{Body, Frame, Incoming};
use hyper::header::{self, HeaderValue};
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Comportement d'un fichier servi.
#[expect(
    clippy::struct_excessive_bools,
    reason = "interrupteurs indépendants d'un faux serveur de test"
)]
#[derive(Debug, Clone)]
pub struct FileSpec {
    /// Contenu.
    pub content: Bytes,
    /// Plages acceptées (`206`).
    pub ranges: bool,
    /// `Content-Length` envoyé (sinon taille inconnue, corps fermé en fin de flux).
    pub content_length: bool,
    /// En-tête `ETag`.
    pub etag: Option<String>,
    /// En-tête `Last-Modified`.
    pub last_modified: Option<String>,
    /// En-tête `Content-Disposition`.
    pub content_disposition: Option<String>,
    /// En-tête `Content-Type`.
    pub content_type: String,
    /// Coupe la connexion après ce nombre d'octets envoyés dans une réponse, pour les N premières
    /// réponses (`cut_responses`).
    pub cut_after: Option<u64>,
    /// Nombre de réponses coupées (puis service normal).
    pub cut_responses: usize,
    /// Silence (plus rien n'est envoyé, connexion gardée) après ce nombre d'octets, pour la
    /// première réponse seulement.
    pub stall_after: Option<u64>,
    /// Débit maximal par réponse.
    pub bytes_per_second: Option<u64>,
    /// Statuts renvoyés aux premières requêtes (ex. `[503, 503]`), avec `Retry-After: 1` ; `0` :
    /// cette requête est servie normalement (ex. `[0, 503]` : la sonde passe, la suivante échoue).
    pub fail_first: Vec<u16>,
    /// Ignore `Range` et renvoie tout le contenu en `200`.
    pub ignore_range: bool,
    /// `Content-Range` qui annonce un autre début que celui demandé.
    pub wrong_content_range: bool,
    /// Connexions simultanées au plus sur ce chemin (au-delà : `503`).
    pub max_connections: Option<usize>,
    /// Après N requêtes, le contenu devient celui-ci (avec un autre `ETag`).
    pub change_after: Option<(usize, Bytes)>,
    /// Après N requêtes, une page HTML d'erreur remplace le fichier (lien expiré).
    pub html_after: Option<usize>,
    /// En-têtes de réponse énormes.
    pub huge_headers: bool,
    /// Taille annoncée dans `Content-Range` à la place de la vraie (fichier géant simulé).
    pub announced_size: Option<u64>,
}

impl FileSpec {
    /// Fichier sans particularité : plages acceptées, taille connue, `ETag` fort.
    pub fn new(content: impl Into<Bytes>) -> Self {
        Self {
            content: content.into(),
            ranges: true,
            content_length: true,
            etag: Some("\"tresse-v1\"".to_owned()),
            last_modified: Some("Sun, 30 Nov 2026 12:00:00 GMT".to_owned()),
            content_disposition: None,
            content_type: "application/octet-stream".to_owned(),
            cut_after: None,
            cut_responses: 0,
            stall_after: None,
            bytes_per_second: None,
            fail_first: Vec::new(),
            ignore_range: false,
            wrong_content_range: false,
            max_connections: None,
            change_after: None,
            html_after: None,
            huge_headers: false,
            announced_size: None,
        }
    }
}

/// Requête reçue, pour les vérifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged {
    /// Méthode.
    pub method: String,
    /// Chemin et requête.
    pub path: String,
    /// En-tête `Range`.
    pub range: Option<String>,
    /// En-tête `If-Range`.
    pub if_range: Option<String>,
    /// En-tête `Cookie`.
    pub cookie: Option<String>,
    /// En-tête `Authorization`.
    pub authorization: Option<String>,
    /// En-tête `User-Agent`.
    pub user_agent: Option<String>,
    /// En-tête `Referer`.
    pub referer: Option<String>,
}

enum Route {
    File(Box<FileSpec>),
    Redirect { status: u16, location: String },
}

#[derive(Default)]
struct Shared {
    routes: Mutex<HashMap<String, Route>>,
    log: Mutex<Vec<Logged>>,
    requests: Mutex<HashMap<String, usize>>,
    active: Mutex<HashMap<String, usize>>,
    connections: AtomicUsize,
}

/// Faux serveur HTTP/1.1 sur 127.0.0.1.
#[derive(Debug)]
pub struct FakeServer {
    addr: SocketAddr,
    shared: Arc<SharedHandle>,
    accept: JoinHandle<()>,
}

/// Enveloppe pour `Debug`.
struct SharedHandle(Shared);

impl std::fmt::Debug for SharedHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

impl FakeServer {
    /// Démarre le serveur sur un port libre.
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let addr = listener.local_addr()?;
        let shared = Arc::new(SharedHandle(Shared::default()));
        let accept_shared = Arc::clone(&shared);
        let accept = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                accept_shared.0.connections.fetch_add(1, Ordering::SeqCst);
                // Comme nginx et Apache en keep-alive : sans TCP_NODELAY, l'algorithme de Nagle et
                // l'accusé de réception retardé ajoutent des dizaines de millisecondes à chaque
                // requête sur une connexion réutilisée (mesuré sur B-05).
                let _ = stream.set_nodelay(true);
                let shared = Arc::clone(&accept_shared);
                tokio::spawn(async move {
                    let service = service_fn(move |request| {
                        std::future::ready(Ok::<_, Infallible>(handle(&shared, &request)))
                    });
                    // Coupures volontaires et clients partis : erreurs attendues.
                    let _ = hyper::server::conn::http1::Builder::new()
                        .max_buf_size(64 * 1024)
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        Ok(Self {
            addr,
            shared,
            accept,
        })
    }

    /// Adresse complète d'un chemin (`/fichier.iso` -> `http://127.0.0.1:port/fichier.iso`).
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// Port d'écoute.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// Sert un fichier sur `path`.
    pub fn serve(&self, path: &str, spec: FileSpec) {
        lock(&self.shared.0.routes).insert(path.to_owned(), Route::File(Box::new(spec)));
    }

    /// Redirige `path` vers `location` (absolue ou relative).
    pub fn redirect(&self, path: &str, status: u16, location: &str) {
        lock(&self.shared.0.routes).insert(
            path.to_owned(),
            Route::Redirect {
                status,
                location: location.to_owned(),
            },
        );
    }

    /// Requêtes reçues, dans l'ordre.
    pub fn log(&self) -> Vec<Logged> {
        lock(&self.shared.0.log).clone()
    }

    /// Requêtes reçues sur un chemin.
    pub fn requests(&self, path: &str) -> usize {
        lock(&self.shared.0.requests)
            .get(path)
            .copied()
            .unwrap_or_default()
    }

    /// Connexions TCP acceptées depuis le démarrage.
    pub fn connections(&self) -> usize {
        self.shared.0.connections.load(Ordering::SeqCst)
    }

    /// Oublie les requêtes reçues et leurs compteurs (journal, fautes des premières requêtes) :
    /// une longue campagne qui réutilise ses chemins garde une mémoire bornée et rejoue ses fautes.
    pub fn forget_requests(&self) {
        lock(&self.shared.0.log).clear();
        lock(&self.shared.0.requests).clear();
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.accept.abort();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn header(request: &Request<Incoming>, name: header::HeaderName) -> Option<String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Libère la place d'une connexion active à la fin de la réponse.
struct ActiveGuard {
    shared: Arc<SharedHandle>,
    path: String,
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        if let Some(count) = lock(&self.shared.0.active).get_mut(&self.path) {
            *count = count.saturating_sub(1);
        }
    }
}

fn handle(shared: &Arc<SharedHandle>, request: &Request<Incoming>) -> Response<Streamed> {
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |p| p.as_str())
        .to_owned();
    let route_path = request.uri().path().to_owned();
    lock(&shared.0.log).push(Logged {
        method: request.method().to_string(),
        path: path.clone(),
        range: header(request, header::RANGE),
        if_range: header(request, header::IF_RANGE),
        cookie: header(request, header::COOKIE),
        authorization: header(request, header::AUTHORIZATION),
        user_agent: header(request, header::USER_AGENT),
        referer: header(request, header::REFERER),
    });
    let count = {
        let mut requests = lock(&shared.0.requests);
        let entry = requests.entry(route_path.clone()).or_default();
        *entry += 1;
        *entry
    };
    let route = {
        let routes = lock(&shared.0.routes);
        match routes.get(&route_path) {
            None => None,
            Some(Route::Redirect { status, location }) => Some(Err((*status, location.clone()))),
            Some(Route::File(spec)) => Some(Ok(spec.as_ref().clone())),
        }
    };
    match route {
        None => simple(StatusCode::NOT_FOUND, "text/plain", "introuvable"),
        Some(Err((status, location))) => {
            let mut response = simple(
                StatusCode::from_u16(status).unwrap_or(StatusCode::FOUND),
                "text/plain",
                "",
            );
            if let Ok(value) = HeaderValue::from_str(&location) {
                response.headers_mut().insert(header::LOCATION, value);
            }
            response
        }
        Some(Ok(spec)) => {
            let range = header(request, header::RANGE);
            let if_range = header(request, header::IF_RANGE);
            serve_file(
                shared,
                &route_path,
                &spec,
                count,
                (range.as_deref(), if_range.as_deref()),
            )
        }
    }
}

fn simple(status: StatusCode, content_type: &str, body: &'static str) -> Response<Streamed> {
    let mut response = Response::new(Streamed::full(Bytes::from_static(body.as_bytes())));
    *response.status_mut() = status;
    if let Ok(value) = HeaderValue::from_str(content_type) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response
}

fn serve_file(
    shared: &Arc<SharedHandle>,
    path: &str,
    spec: &FileSpec,
    count: usize,
    (range, if_range): (Option<&str>, Option<&str>),
) -> Response<Streamed> {
    if let Some(&status) = spec
        .fail_first
        .get(count - 1)
        .filter(|status| **status != 0)
    {
        let mut response = simple(
            StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
            "text/plain",
            "plus tard",
        );
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
        return response;
    }
    if spec.html_after.is_some_and(|after| count > after) {
        return simple(
            StatusCode::OK,
            "text/html; charset=utf-8",
            "<!doctype html><title>Lien expiré</title><p>Session expirée.</p>",
        );
    }
    let guard = {
        let mut active = lock(&shared.0.active);
        let current = active.entry(path.to_owned()).or_default();
        if spec.max_connections.is_some_and(|max| *current >= max) {
            return simple(
                StatusCode::SERVICE_UNAVAILABLE,
                "text/plain",
                "trop de connexions",
            );
        }
        *current += 1;
        ActiveGuard {
            shared: Arc::clone(shared),
            path: path.to_owned(),
        }
    };
    let (content, etag) = match &spec.change_after {
        Some((after, changed)) if count > *after => {
            (changed.clone(), Some("\"tresse-v2\"".to_owned()))
        }
        _ => (spec.content.clone(), spec.etag.clone()),
    };
    let total = content.len() as u64;
    // If-Range qui ne correspond plus : tout le contenu, en 200 (RFC 9110, 13.1.5).
    let range_still_valid = match (if_range, etag.as_deref()) {
        (None, _) => true,
        (Some(sent), Some(current)) => sent == current,
        (Some(sent), None) => spec.last_modified.as_deref() == Some(sent),
    };
    let requested = range
        .filter(|_| spec.ranges && !spec.ignore_range && range_still_valid)
        .and_then(|value| parse_range(value, total));
    let mut response;
    match requested {
        Some(Err(())) => {
            response = simple(StatusCode::RANGE_NOT_SATISFIABLE, "text/plain", "");
            if let Ok(value) = HeaderValue::from_str(&format!("bytes */{total}")) {
                response.headers_mut().insert(header::CONTENT_RANGE, value);
            }
            return response;
        }
        Some(Ok((start, end))) => {
            let slice = content.slice(usize_of(start)..=usize_of(end));
            response = Response::new(stream(spec, count, slice, guard));
            *response.status_mut() = StatusCode::PARTIAL_CONTENT;
            let shown = if spec.wrong_content_range {
                start + 1
            } else {
                start
            };
            let shown_end = shown + (end - start);
            let announced = spec.announced_size.unwrap_or(total);
            if let Ok(value) =
                HeaderValue::from_str(&format!("bytes {shown}-{shown_end}/{announced}"))
            {
                response.headers_mut().insert(header::CONTENT_RANGE, value);
            }
            if spec.content_length {
                response
                    .headers_mut()
                    .insert(header::CONTENT_LENGTH, HeaderValue::from(end - start + 1));
            }
        }
        None => {
            response = Response::new(stream(spec, count, content, guard));
            if spec.content_length {
                response
                    .headers_mut()
                    .insert(header::CONTENT_LENGTH, HeaderValue::from(total));
            }
        }
    }
    set_headers(&mut response, spec, etag);
    response
}

fn set_headers(response: &mut Response<Streamed>, spec: &FileSpec, etag: Option<String>) {
    let headers = response.headers_mut();
    if spec.ranges {
        headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    for (name, value) in [
        (header::ETAG, etag),
        (header::LAST_MODIFIED, spec.last_modified.clone()),
        (
            header::CONTENT_DISPOSITION,
            spec.content_disposition.clone(),
        ),
        (header::CONTENT_TYPE, Some(spec.content_type.clone())),
    ] {
        if let Some(value) = value.and_then(|v| HeaderValue::from_str(&v).ok()) {
            headers.insert(name, value);
        }
    }
    if spec.huge_headers {
        let big = "x".repeat(32 * 1024);
        if let Ok(value) = HeaderValue::from_str(&big) {
            headers.insert("x-tresse-enorme", value);
        }
    }
}

fn usize_of(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// `bytes=a-b`, `bytes=a-`, `bytes=-n` ; `Err` si la plage n'est pas satisfaisable.
fn parse_range(value: &str, total: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = value.strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    if total == 0 {
        return Some(Err(()));
    }
    let (start, end) = if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        (total.saturating_sub(suffix), total - 1)
    } else {
        let start: u64 = start.parse().ok()?;
        let end = if end.is_empty() {
            total - 1
        } else {
            end.parse::<u64>().ok()?.min(total - 1)
        };
        (start, end)
    };
    if start > end || start >= total {
        return Some(Err(()));
    }
    Some(Ok((start, end)))
}

fn stream(spec: &FileSpec, count: usize, content: Bytes, guard: ActiveGuard) -> Streamed {
    let (sender, receiver) = mpsc::channel(4);
    let cut = spec.cut_after.filter(|_| count <= spec.cut_responses);
    let stall = spec.stall_after.filter(|_| count == 1);
    let rate = spec.bytes_per_second;
    tokio::spawn(async move {
        let _guard = guard;
        let chunk = 16 * 1024;
        let mut sent = 0_u64;
        let mut offset = 0;
        while offset < content.len() {
            let mut end = (offset + chunk).min(content.len());
            if let Some(limit) = cut.or(stall) {
                let room = usize_of(limit.saturating_sub(sent));
                end = end.min(offset + room);
            }
            if end > offset {
                let piece = content.slice(offset..end);
                let piece_len = u64::try_from(piece.len()).unwrap_or(u64::MAX);
                sent += piece_len;
                offset = end;
                if sender.send(Ok(Frame::data(piece))).await.is_err() {
                    return;
                }
                if let Some(rate) = rate {
                    // Attente proportionnelle au morceau envoyé : débit moyen tenu.
                    let wait = piece_len.saturating_mul(1000) / rate.max(1);
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                }
            }
            if cut.is_some_and(|limit| sent >= limit) {
                // Erreur de corps : hyper ferme la connexion au milieu de la réponse.
                let _ = sender.send(Err(Cut)).await;
                return;
            }
            if stall.is_some_and(|limit| sent >= limit) {
                // Silence jusqu'au départ du client.
                sender.closed().await;
                return;
            }
        }
    });
    Streamed::Channel(receiver)
}

/// Coupure volontaire de la connexion.
#[derive(Debug)]
pub struct Cut;

impl std::fmt::Display for Cut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("coupure volontaire")
    }
}

impl std::error::Error for Cut {}

/// Corps de réponse : entier, ou envoyé morceau par morceau par une tâche.
enum Streamed {
    Full(Full<Bytes>),
    Channel(mpsc::Receiver<Result<Frame<Bytes>, Cut>>),
}

impl Streamed {
    fn full(bytes: Bytes) -> Self {
        Self::Full(Full::new(bytes))
    }
}

impl Body for Streamed {
    type Data = Bytes;
    type Error = Cut;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.get_mut() {
            Self::Full(full) => Pin::new(full)
                .poll_frame(cx)
                .map(|frame| frame.map(|result| result.map_err(|never| match never {}))),
            Self::Channel(receiver) => receiver.poll_recv(cx),
        }
    }
}
