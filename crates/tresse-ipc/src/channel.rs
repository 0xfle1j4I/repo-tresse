//! Canal local (ADR-0006) : socket Unix réservée à l'utilisateur, ou tube nommé Windows ; client
//! bloquant (hôte natif, seconde instance). Le serveur, asynchrone, est dans `tresse-service`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::frame::{MAX_LINKS_REQUEST, MAX_REPLY, read_frame, write_frame};
use crate::handshake::{CHALLENGE_LEN, ClientHello};
use crate::{IpcError, Secret};

/// Identifiant de l'application (Tauri) : nom de son dossier de données.
pub const APP_IDENTIFIER: &str = "app.tresse.desktop";
/// Variable qui remplace le dossier de données (tests, installation portable) ; le canal s'y trouve
/// alors aussi.
pub const DATA_DIR_VARIABLE: &str = "TRESSE_DATA_DIR";
/// Délai d'une lecture ou d'une écriture sur le canal (Unix ; sous Windows, le garde-fou de l'hôte).
#[cfg(unix)]
const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// Fichier repère d'une installation portable (archive Windows) : posé à côté de l'exécutable, il
/// met toutes les données (base, secret du canal, outils, journaux) dans `donnees/` à côté de lui.
/// L'application et l'hôte natif, dans le même dossier, trouvent ainsi les mêmes données.
pub const PORTABLE_MARKER: &str = "tresse-portable.txt";

/// Dossier de données de l'application, calculé comme Tauri (`app_data_dir`), sauf choix explicite.
pub fn data_dir() -> Option<PathBuf> {
    explicit_data_dir().or_else(|| base_data_dir().map(|base| base.join(APP_IDENTIFIER)))
}

/// Dossier de données choisi explicitement : `TRESSE_DATA_DIR` (tests), sinon installation portable.
/// `None` : emplacements habituels du système (données, outils et journaux séparés).
pub fn explicit_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(DATA_DIR_VARIABLE)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
    {
        return Some(dir);
    }
    portable_dir(&std::env::current_exe().ok()?)
}

/// `<dossier du programme>/donnees` si le repère portable est à côté du programme.
fn portable_dir(program: &Path) -> Option<PathBuf> {
    let dir = program.parent()?;
    dir.join(PORTABLE_MARKER)
        .is_file()
        .then(|| dir.join("donnees"))
}

#[cfg(windows)]
fn base_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}

#[cfg(not(windows))]
fn base_data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute())
                .map(|home| home.join(".local").join("share"))
        })
}

/// Fichier du secret local, dans le dossier de données.
pub fn secret_path(data_dir: &Path) -> PathBuf {
    data_dir.join("canal.secret")
}

/// Adresse du canal local de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    #[cfg(unix)]
    socket: PathBuf,
    #[cfg(windows)]
    pipe: String,
}

impl Endpoint {
    /// Linux : `$XDG_RUNTIME_DIR/tresse/canal.sock` (dossier 0700), sinon `<données>/canal.sock` ;
    /// Windows : `\\.\pipe\tresse-<empreinte du dossier de données>`, propre à l'utilisateur.
    pub fn for_data_dir(data_dir: &Path) -> Self {
        #[cfg(unix)]
        {
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute() && dir.is_dir());
            let dir = match (explicit_data_dir(), runtime) {
                (None, Some(runtime)) => runtime.join("tresse"),
                _ => data_dir.to_path_buf(),
            };
            Self {
                socket: dir.join("canal.sock"),
            }
        }
        #[cfg(windows)]
        {
            use sha2::{Digest, Sha256};
            use std::fmt::Write as _;
            let digest = Sha256::digest(data_dir.to_string_lossy().to_lowercase().as_bytes());
            let hex = digest.iter().take(8).fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            });
            Self {
                pipe: format!(r"\\.\pipe\tresse-{hex}"),
            }
        }
    }

    /// Socket Unix donnée (tests, installation particulière).
    #[cfg(unix)]
    pub fn socket_at(path: impl Into<PathBuf>) -> Self {
        Self {
            socket: path.into(),
        }
    }

    /// Socket Unix.
    #[cfg(unix)]
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Tube nommé Windows.
    #[cfg(windows)]
    pub fn pipe(&self) -> &str {
        &self.pipe
    }
}

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = std::fs::File;

/// Connexion authentifiée à l'application.
#[derive(Debug)]
pub struct Connection {
    stream: Stream,
}

/// Se connecte puis prouve son identité, après avoir vérifié celle du serveur (NEW-10) ; réessaie
/// pendant `patience` tant que le canal n'existe pas (application en cours de démarrage).
pub fn connect(
    endpoint: &Endpoint,
    secret: &Secret,
    patience: Duration,
) -> Result<Connection, IpcError> {
    let deadline = Instant::now() + patience;
    loop {
        match open(endpoint) {
            Ok(stream) => return handshake(stream, secret),
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err(IpcError::Unreachable),
        }
    }
}

#[cfg(unix)]
fn open(endpoint: &Endpoint) -> std::io::Result<Stream> {
    let stream = Stream::connect(&endpoint.socket)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    Ok(stream)
}

#[cfg(windows)]
fn open(endpoint: &Endpoint) -> std::io::Result<Stream> {
    // Un tube nommé s'ouvre comme un fichier ; occupé ou absent : nouvel essai plus tard.
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&endpoint.pipe)
}

fn handshake(mut stream: Stream, secret: &Secret) -> Result<Connection, IpcError> {
    let (hello, first) = ClientHello::start()?;
    stream.write_all(&first)?;
    let mut challenge = [0_u8; CHALLENGE_LEN];
    stream.read_exact(&mut challenge)?;
    // Serveur imposteur : erreur ici, rien d'autre ne part.
    let proof = hello.finish(secret, &challenge)?;
    stream.write_all(&proof)?;
    stream.flush()?;
    Ok(Connection { stream })
}

impl Connection {
    /// Envoie une requête et attend la réponse (1 Mio au plus).
    pub fn exchange(&mut self, request: &[u8]) -> Result<Vec<u8>, IpcError> {
        write_frame(&mut self.stream, request, MAX_LINKS_REQUEST)?;
        read_frame(&mut self.stream, MAX_REPLY)?.ok_or(IpcError::Truncated)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::time::Duration;

    use super::{Endpoint, connect};
    use crate::frame::{MAX_REQUEST, read_frame, write_frame};
    use crate::handshake::{HELLO_LEN, PROOF_LEN, ServerChallenge};
    use crate::{IpcError, Secret};

    fn endpoint(dir: &std::path::Path) -> Endpoint {
        Endpoint {
            socket: dir.join("canal.sock"),
        }
    }

    /// Serveur d'essai : une connexion, poignée de main avec `secret`, puis écho de la requête.
    fn serve_once(
        listener: UnixListener,
        secret: Secret,
    ) -> std::thread::JoinHandle<Option<Vec<u8>>> {
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut hello = [0_u8; HELLO_LEN];
            stream.read_exact(&mut hello).unwrap();
            let (server, challenge) = ServerChallenge::answer(&secret, &hello).unwrap();
            stream.write_all(&challenge).unwrap();
            let mut proof = [0_u8; PROOF_LEN];
            if stream.read_exact(&mut proof).is_err() {
                // Le client a raccroché : il n'a rien envoyé d'autre.
                return None;
            }
            server.verify(&secret, &proof).unwrap();
            let request = read_frame(&mut stream, MAX_REQUEST).unwrap()?;
            write_frame(&mut stream, br#"{"ok":true,"running":true}"#, MAX_REQUEST).unwrap();
            Some(request)
        })
    }

    #[test]
    fn brw_08_pipe_carries_a_request_and_its_reply() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = endpoint(dir.path());
        let listener = UnixListener::bind(endpoint.socket()).unwrap();
        let server = serve_once(listener, Secret::from_bytes([3; 32]));
        let mut connection = connect(
            &endpoint,
            &Secret::from_bytes([3; 32]),
            Duration::from_secs(5),
        )
        .unwrap();
        let reply = connection.exchange(br#"{"type":"ping"}"#).unwrap();
        assert_eq!(reply, br#"{"ok":true,"running":true}"#);
        assert_eq!(server.join().unwrap().unwrap(), br#"{"type":"ping"}"#);
    }

    #[test]
    fn new_10_the_client_sends_nothing_to_an_impostor() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = endpoint(dir.path());
        let listener = UnixListener::bind(endpoint.socket()).unwrap();
        // Le serveur ne connaît pas le bon secret.
        let server = serve_once(listener, Secret::from_bytes([9; 32]));
        let refused = connect(
            &endpoint,
            &Secret::from_bytes([3; 32]),
            Duration::from_secs(5),
        );
        assert!(matches!(refused, Err(IpcError::ImpostorServer)));
        assert_eq!(server.join().unwrap(), None, "aucune requête reçue");
    }

    #[test]
    fn an_absent_application_is_reported_after_the_patience() {
        let dir = tempfile::tempdir().unwrap();
        let start = std::time::Instant::now();
        let refused = connect(
            &endpoint(dir.path()),
            &Secret::from_bytes([3; 32]),
            Duration::from_millis(300),
        );
        assert!(matches!(refused, Err(IpcError::Unreachable)));
        assert!(start.elapsed() >= Duration::from_millis(300));
    }
}

#[cfg(test)]
mod portable_tests {
    use super::{PORTABLE_MARKER, portable_dir};

    #[test]
    fn the_portable_marker_puts_the_data_next_to_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("tresse-desktop.exe");
        assert_eq!(portable_dir(&program), None);
        std::fs::write(dir.path().join(PORTABLE_MARKER), "portable").unwrap();
        assert_eq!(portable_dir(&program), Some(dir.path().join("donnees")));
        // Un dossier du même nom n'est pas le repère.
        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir(other.path().join(PORTABLE_MARKER)).unwrap();
        assert_eq!(portable_dir(&other.path().join("tresse-host")), None);
    }
}
