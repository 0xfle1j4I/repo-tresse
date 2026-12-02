//! Lancement des outils (T5.2, ADR-0007).
//!
//! - Jamais de shell : programme désigné par son chemin absolu, arguments en liste.
//! - Dossier de travail vide et dédié : jamais le dossier Téléchargements, où un fichier reçu
//!   pourrait se faire passer pour une bibliothèque (Windows) ou une configuration.
//! - Variables `PYTHON*` du parent retirées, puis `PYTHONIOENCODING=utf-8` et `PYTHONUTF8=1` (titres
//!   non latins transmis intacts).
//! - Arbre de processus tué à l'annulation, à l'expiration du délai et à l'abandon (groupe de
//!   processus sous Unix, objet de tâche sous Windows : ffmpeg lancé par yt-dlp part aussi), sans
//!   fenêtre de console sous Windows.
//! - Sortie lue ligne par ligne, lignes bornées ; sortie complète (réponse JSON) bornée aussi.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Longueur maximale d'une ligne transmise (au-delà, la ligne est coupée).
pub const MAX_LINE_BYTES: usize = 64 * 1024;
/// Lignes en attente au plus entre la lecture et leur traitement.
const QUEUE: usize = 256;

/// `CREATE_NO_WINDOW` : pas de fenêtre de console pour un programme lancé par l'application.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Ce qu'il faut faire de la sortie standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdout {
    /// Lignes transmises une à une (téléchargement).
    Lines,
    /// Sortie gardée en entier, jusqu'à cette taille (réponse JSON d'une analyse).
    Collect {
        /// Taille maximale, en octets.
        max_bytes: usize,
    },
}

/// Un lancement.
#[derive(Debug, Clone)]
pub struct Launch<'a> {
    /// Programme (chemin absolu).
    pub program: &'a Path,
    /// Arguments.
    pub arguments: &'a [OsString],
    /// Dossier de travail vide et dédié.
    pub work_dir: &'a Path,
    /// Sortie standard.
    pub stdout: Stdout,
    /// Délai maximal ; au-delà, l'arbre de processus est tué.
    pub timeout: Option<Duration>,
}

/// Fin d'un programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Code de sortie 0.
    pub success: bool,
    /// Code de sortie (aucun pour un programme tué par un signal).
    pub code: Option<i32>,
    /// Dernière ligne `ERROR:` de la sortie d'erreur.
    pub last_error: Option<String>,
    /// Sortie standard gardée (mode [`Stdout::Collect`]).
    pub stdout: Vec<u8>,
}

/// Échec du lancement.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RunError {
    /// Programme impossible à lancer (absent, non exécutable, bloqué par l'antivirus...).
    #[error("programme impossible à lancer")]
    Spawn(#[source] io::Error),
    /// Arrêté à la demande.
    #[error("arrêté")]
    Cancelled,
    /// Délai dépassé.
    #[error("délai dépassé")]
    TimedOut,
    /// Sortie au-delà de la taille admise.
    #[error("sortie trop volumineuse")]
    OutputTooLarge,
    /// Lecture de la sortie ou attente impossible.
    #[error("lecture de la sortie impossible")]
    Io(#[source] io::Error),
}

/// Une ligne de sortie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Sortie standard.
    Stdout,
    /// Sortie d'erreur.
    Stderr,
}

/// Lance un programme et transmet chaque ligne à `on_line` (sortie standard en mode
/// [`Stdout::Lines`], sortie d'erreur toujours).
pub async fn run(
    launch: &Launch<'_>,
    mut on_line: impl FnMut(Stream, &str) + Send,
    cancel: &CancellationToken,
) -> Result<Outcome, RunError> {
    let mut child = Guard::spawn(launch)?;
    let (lines, mut received) = mpsc::channel::<(Stream, String)>(QUEUE);
    let stderr = child
        .0
        .stderr()
        .take()
        .map(|stderr| tokio::spawn(read_lines(stderr, Stream::Stderr, lines.clone())));
    let stdout = child.0.stdout().take();
    let collected = match (launch.stdout, stdout) {
        (Stdout::Lines, Some(stdout)) => {
            tokio::spawn(read_lines(stdout, Stream::Stdout, lines.clone()));
            None
        }
        (Stdout::Collect { max_bytes }, Some(stdout)) => {
            Some(tokio::spawn(read_all(stdout, max_bytes)))
        }
        (_, None) => None,
    };
    drop(lines);

    let deadline = launch
        .timeout
        .map(|timeout| tokio::time::Instant::now() + timeout);
    let mut last_error = None;
    loop {
        tokio::select! {
            line = received.recv() => {
                let Some((stream, text)) = line else {
                    break;
                };
                if stream == Stream::Stderr && text.starts_with("ERROR:") {
                    last_error = Some(text.clone());
                }
                on_line(stream, &text);
            }
            () = cancel.cancelled() => {
                child.kill().await;
                return Err(RunError::Cancelled);
            }
            () = sleep_until(deadline) => {
                child.kill().await;
                return Err(RunError::TimedOut);
            }
        }
    }
    if let Some(stderr) = stderr {
        let _ = stderr.await;
    }
    let stdout = match collected {
        Some(task) => {
            // La lecture complète se termine avec le programme ; le délai et l'annulation
            // s'appliquent encore.
            let read = tokio::select! {
                read = task => read.map_err(|_| RunError::Io(io::Error::other("lecture interrompue")))?,
                () = cancel.cancelled() => {
                    child.kill().await;
                    return Err(RunError::Cancelled);
                }
                () = sleep_until(deadline) => {
                    child.kill().await;
                    return Err(RunError::TimedOut);
                }
            };
            match read {
                Ok(bytes) => bytes,
                Err(error) => {
                    child.kill().await;
                    return Err(error);
                }
            }
        }
        None => Vec::new(),
    };
    let status = tokio::select! {
        status = child.wait() => status.map_err(RunError::Io)?,
        () = cancel.cancelled() => {
            child.kill().await;
            return Err(RunError::Cancelled);
        }
        () = sleep_until(deadline) => {
            child.kill().await;
            return Err(RunError::TimedOut);
        }
    };
    Ok(Outcome {
        success: status.success(),
        code: status.code(),
        last_error,
        stdout,
    })
}

async fn sleep_until(deadline: Option<tokio::time::Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// Enfant lancé ; tué (avec ses descendants) s'il est abandonné avant sa fin.
struct Guard(Box<dyn ChildWrapper>, bool);

impl Guard {
    fn spawn(launch: &Launch<'_>) -> Result<Self, RunError> {
        let mut command = tokio::process::Command::new(launch.program);
        command
            .args(launch.arguments)
            .current_dir(launch.work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, _) in std::env::vars_os() {
            let python = name
                .to_str()
                .is_some_and(|name| name.to_ascii_uppercase().starts_with("PYTHON"));
            if python {
                command.env_remove(&name);
            }
        }
        command
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1");
        let mut wrapped = CommandWrap::from(command);
        #[cfg(unix)]
        wrapped.wrap(process_wrap::tokio::ProcessGroup::leader());
        #[cfg(windows)]
        {
            wrapped.wrap(process_wrap::tokio::CreationFlags(CREATE_NO_WINDOW));
            wrapped.wrap(process_wrap::tokio::JobObject);
        }
        wrapped.wrap(KillOnDrop);
        let child = wrapped.spawn().map_err(RunError::Spawn)?;
        Ok(Self(child, false))
    }

    async fn wait(&mut self) -> io::Result<std::process::ExitStatus> {
        let status = self.0.wait().await;
        self.1 = true;
        status
    }

    /// Tue l'arbre de processus et attend sa fin.
    async fn kill(&mut self) {
        let _ = self.0.start_kill();
        let _ = self.0.wait().await;
        self.1 = true;
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.1 {
            // Groupe de processus (Unix) ou objet de tâche (Windows) : les descendants aussi.
            let _ = self.0.start_kill();
        }
    }
}

/// Transmet les lignes d'un flux, coupées à [`MAX_LINE_BYTES`].
async fn read_lines(
    stream: impl AsyncRead + Unpin,
    kind: Stream,
    lines: mpsc::Sender<(Stream, String)>,
) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    while let Ok(true) = next_line(&mut reader, &mut line, MAX_LINE_BYTES).await {
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\r', '\n']);
        if lines.send((kind, text.to_owned())).await.is_err() {
            return;
        }
    }
}

/// Lit la prochaine ligne dans `line` (sans la fin de ligne), coupée à `max` octets : le reste de
/// la ligne est lu et ignoré. Faux à la fin du flux.
async fn next_line(
    reader: &mut (impl AsyncBufRead + Unpin),
    line: &mut Vec<u8>,
    max: usize,
) -> io::Result<bool> {
    line.clear();
    let mut seen = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return Ok(seen);
        }
        seen = true;
        let (part, used, end) = match available.iter().position(|&b| b == b'\n') {
            Some(at) => (available.get(..at).unwrap_or_default(), at + 1, true),
            None => (available, available.len(), false),
        };
        let room = max.saturating_sub(line.len());
        line.extend_from_slice(part.get(..part.len().min(room)).unwrap_or_default());
        reader.consume(used);
        if end {
            return Ok(true);
        }
    }
}

/// Lit toute la sortie, jusqu'à `max` octets.
async fn read_all(stream: impl AsyncRead + Unpin, max: usize) -> Result<Vec<u8>, RunError> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    stream
        .take(limit)
        .read_to_end(&mut bytes)
        .await
        .map_err(RunError::Io)?;
    if bytes.len() > max {
        return Err(RunError::OutputTooLarge);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use tokio::io::BufReader;

    use super::next_line;

    #[tokio::test]
    async fn lines_are_split_and_bounded() {
        let input: &[u8] = b"un\r\ndeux\ntrois-tres-longue\n\nfin";
        let mut reader = BufReader::with_capacity(4, input);
        let mut line = Vec::new();
        let mut lines = Vec::new();
        while next_line(&mut reader, &mut line, 5).await.unwrap() {
            lines.push(String::from_utf8(line.clone()).unwrap());
        }
        assert_eq!(lines, ["un\r", "deux", "trois", "", "fin"]);
    }
}
