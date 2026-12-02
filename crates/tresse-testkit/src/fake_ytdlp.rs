//! Faux yt-dlp (T5.7) : rejoue des sorties au format de yt-dlp selon le chemin de l'adresse, sans
//! réseau. Un binaire de test l'appelle quand il est lancé avec `--ignore-config` en premier
//! argument (il se lance lui-même à la place de yt-dlp).
//!
//! Contrat vérifié à chaque appel : `--ignore-config` en tête, `--` juste avant l'adresse, jamais
//! `-U` ni `--exec` ; sinon, code 2 et `ERROR: arguments non conformes`.
//!
//! Scénarios (dernier segment du chemin de l'adresse) :
//! - téléchargement : `ok` (vidéo + audio séparés, fusion, sous-titre resté à côté), `indisponible`,
//!   `reseau`, `lent` (un petit-enfant écrit son PID dans `enfant.pid` du dossier, puis tous deux
//!   attendent), `sans-fichier`, `hors-dossier` ;
//! - analyse (`-J`) : `ok`, `playlist`, `indisponible`, `lent`.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Titre de la vidéo du scénario `ok`.
pub const TITLE: &str = "Mon clip : essai";
/// Contenu du fichier final du scénario `ok`.
pub const FINAL_CONTENT: &[u8] = b"faux mp4 fusionne";

/// Point d'entrée : renvoie le code de sortie.
pub fn main(args: &[OsString]) -> u8 {
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if let Some(at) = args.iter().position(|arg| arg == "--enfant") {
        return child(args.get(at + 1).map(PathBuf::from));
    }
    let Some(url) = check(&args) else {
        return fail("ERROR: arguments non conformes", 2);
    };
    let scenario = url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .unwrap_or_default()
        .to_owned();
    if args.iter().any(|arg| arg == "-J") {
        analyze(&scenario)
    } else {
        download(&args, &scenario)
    }
}

/// Adresse, si les arguments respectent le contrat.
fn check(args: &[String]) -> Option<String> {
    let forbidden = ["-U", "--update", "--exec", "--exec-before-download"];
    let end = args.len().checked_sub(2)?;
    let conform = args.first().is_some_and(|arg| arg == "--ignore-config")
        && args.get(end).is_some_and(|arg| arg == "--")
        && !args
            .get(..end)?
            .iter()
            .any(|arg| forbidden.contains(&arg.as_str()));
    conform.then(|| args.get(end + 1).cloned()).flatten()
}

fn analyze(scenario: &str) -> u8 {
    match scenario {
        "ok" => out(
            r#"{"_type": "video", "title": "Mon clip : essai", "duration": 10, "webpage_url": "https://exemple.invalid/ok", "formats": [{"format_id": "137", "ext": "mp4", "height": 1080, "vcodec": "avc1.640028", "acodec": "none", "filesize": 2000}, {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 1000}]}"#,
        ),
        "playlist" => out(
            r#"{"_type": "playlist", "title": "Ma playlist", "entries": [{"url": "https://exemple.invalid/ok", "title": "Un", "duration": 10}, {"url": "https://exemple.invalid/indisponible", "title": "Deux"}]}"#,
        ),
        "lent" => {
            std::thread::sleep(Duration::from_secs(60));
            0
        }
        _ => fail(
            "ERROR: [youtube] abc: Video unavailable. This video has been removed",
            1,
        ),
    }
}

fn download(args: &[String], scenario: &str) -> u8 {
    let Some((dir, stem)) = output(args) else {
        return fail("ERROR: modèle de sortie absent", 2);
    };
    let path = |suffix: &str| dir.join(format!("{stem}.{suffix}"));
    let final_path = path("mp4");
    match scenario {
        "ok" => {
            out(&format!("TRESSE_NAME {}", json(&final_path)));
            out(&format!("TRESSE_TITLE {}", json_text(TITLE)));
            out("TRESSE_FORMATS 137+140");
            out(&format!("TRESSE_SIZE {}", FINAL_CONTENT.len()));
            out("[download] Destination: (bruit ignoré)");
            let _ = std::fs::write(path("f137.mp4"), b"video");
            out("TRESSE_PROGRESS 137|downloading|5|10|NA");
            out("TRESSE_PROGRESS 137|finished|10|10|NA");
            let _ = std::fs::write(path("f140.m4a"), b"audio");
            out("TRESSE_PROGRESS 140|downloading|3|7|NA");
            out("TRESSE_PROGRESS 140|finished|7|7|NA");
            out("TRESSE_POST Merger|started");
            let _ = std::fs::write(&final_path, FINAL_CONTENT);
            let _ = std::fs::remove_file(path("f137.mp4"));
            let _ = std::fs::remove_file(path("f140.m4a"));
            // Sous-titre que l'intégration a laissé à côté.
            let _ = std::fs::write(path("fr.vtt"), b"WEBVTT");
            out(&format!("TRESSE_FILE {}", json(&final_path)));
            0
        }
        "reseau" => fail(
            "ERROR: unable to download video data: <urlopen error [Errno -3] Temporary failure \
             in name resolution>",
            1,
        ),
        "lent" => slow(&dir, &final_path),
        "sans-fichier" => 0,
        "hors-dossier" => {
            let outside = std::env::temp_dir().join("tresse-hors-dossier.mp4");
            let _ = std::fs::write(&outside, b"x");
            out(&format!("TRESSE_FILE {}", json(&outside)));
            0
        }
        _ => fail(
            "ERROR: [youtube] abc: Video unavailable. This video has been removed",
            1,
        ),
    }
}

/// Lance un petit-enfant qui écrit son PID, attend qu'il l'ait écrit, annonce une progression,
/// puis attend (le test l'arrête).
fn slow(dir: &Path, final_path: &Path) -> u8 {
    let pid_file = dir.join("enfant.pid");
    let Ok(program) = std::env::current_exe() else {
        return fail("ERROR: programme introuvable", 2);
    };
    let spawned = std::process::Command::new(program)
        .arg("--ignore-config")
        .arg("--enfant")
        .arg(&pid_file)
        .spawn();
    if spawned.is_err() {
        return fail("ERROR: petit-enfant impossible", 2);
    }
    for _ in 0..500 {
        if pid_file.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    out(&format!("TRESSE_NAME {}", json(final_path)));
    out("TRESSE_FORMATS 18");
    out("TRESSE_PROGRESS 18|downloading|1|10|NA");
    std::thread::sleep(Duration::from_secs(60));
    0
}

/// Petit-enfant : écrit son PID puis attend.
fn child(pid_file: Option<PathBuf>) -> u8 {
    if let Some(pid_file) = pid_file {
        let _ = std::fs::write(pid_file, std::process::id().to_string());
    }
    std::thread::sleep(Duration::from_secs(60));
    0
}

/// Dossier et nom technique tirés du modèle `-o <dossier>/<nom>.%(ext)s`.
fn output(args: &[String]) -> Option<(PathBuf, String)> {
    let at = args.iter().position(|arg| arg == "-o")?;
    let template = args.get(at + 1)?;
    let prefix = template.strip_suffix(".%(ext)s")?.replace("%%", "%");
    let path = PathBuf::from(prefix);
    let stem = path.file_name()?.to_str()?.to_owned();
    Some((path.parent()?.to_path_buf(), stem))
}

fn json(path: &Path) -> String {
    json_text(&path.to_string_lossy())
}

/// Chaîne JSON ASCII, comme `%(...)j` de yt-dlp (`ensure_ascii`).
fn json_text(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            c => {
                let mut units = [0_u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    // Écrire dans une String ne peut pas échouer.
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}

fn out(line: &str) -> u8 {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
    0
}

fn fail(line: &str, code: u8) -> u8 {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{line}");
    let _ = stderr.flush();
    code
}

#[cfg(test)]
mod tests {
    use super::{check, json_text, output};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn the_contract_of_the_arguments_is_checked() {
        assert_eq!(
            check(&args(&["--ignore-config", "-J", "--", "https://x/ok"])).as_deref(),
            Some("https://x/ok")
        );
        assert!(check(&args(&["-J", "--", "https://x/ok"])).is_none());
        assert!(check(&args(&["--ignore-config", "-U", "--", "https://x/ok"])).is_none());
        assert!(check(&args(&["--ignore-config", "https://x/ok"])).is_none());
    }

    #[test]
    fn the_output_template_gives_directory_and_stem() {
        let (dir, stem) = output(&args(&["-o", "/a/100%% b/tresse-81.%(ext)s"])).unwrap();
        assert_eq!(dir.to_str(), Some("/a/100% b"));
        assert_eq!(stem, "tresse-81");
    }

    #[test]
    fn texts_are_json_encoded_in_ascii() {
        assert_eq!(json_text("é \"x\"\n"), r#""\u00e9 \"x\"\u000a""#);
    }
}
