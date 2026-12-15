//! Automatisation du dépôt Tresse : `cargo xtask <commande>`.
//!
//! - `check-layers` : vérifie le sens des dépendances entre crates (ADR-0001, méthodologie 3.3).
//! - `behaviors` : compare le catalogue `docs/04-comportements.md` aux tests du dépôt.
//! - `types` : écrit les types TypeScript du contrat ; `types --check` vérifie qu'ils sont à jour.
//! - `ci` : lance localement les mêmes contrôles que la CI.
//! - `update-tools` : met à jour le manifeste des outils vidéo épinglés (ADR-0007).
//! - `version [X.Y.Z | X.Y.Z-beta.N | --check]` : version unique, recopiée depuis `Cargo.toml`.

mod behaviors;
mod layers;
mod types;
mod update_tools;
mod version;

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, bail};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            say(&format!("[x] {err:#}"));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let root = workspace_root()?;
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "check-layers" => layers::run(&root),
        "behaviors" => behaviors::run(&root),
        "types" => {
            let check = std::env::args().nth(2).is_some_and(|arg| arg == "--check");
            types::run(
                &root,
                if check {
                    types::Mode::Check
                } else {
                    types::Mode::Write
                },
            )
        }
        "ci" => ci(&root),
        "update-tools" => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            update_tools::run(&root, &args)
        }
        "version" => {
            let mode = match std::env::args().nth(2).as_deref() {
                None => version::Mode::Show,
                Some("--check") => version::Mode::Check,
                Some(text) => version::Mode::Set(version::Version::parse(text)?),
            };
            version::run(&root, mode)
        }
        _ => bail!(
            "commande inconnue {command:?} ; disponibles : check-layers, behaviors, types, ci, \
             update-tools, version"
        ),
    }
}

/// Racine du dépôt : `xtask/` est un dossier de premier niveau.
fn workspace_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("racine du dépôt introuvable")
}

/// Cargo qui a lancé xtask (même version de la chaîne d'outils), sinon celui du PATH.
fn cargo() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"))
}

/// Écrit une ligne d'état sur la sortie d'erreur (la sortie standard reste libre pour les données).
fn say(message: &str) {
    // Sortie d'erreur fermée : rien de mieux à faire, le code de sortie porte le résultat.
    let _ = writeln!(std::io::stderr().lock(), "{message}");
}

/// Mêmes étapes que `.github/workflows/ci.yml`, dans le même ordre.
fn ci(root: &Path) -> Result<()> {
    let steps: [(&str, &[&str]); 5] = [
        ("format", &["fmt", "--all", "--check"]),
        (
            "clippy",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
        ),
        ("tests", &["test", "--workspace", "--locked"]),
        ("cargo deny", &["deny", "check"]),
        ("cargo audit", &["audit"]),
    ];
    for (name, args) in steps {
        say(&format!("[*] {name}"));
        let status = Command::new(cargo())
            .args(args)
            .current_dir(root)
            .status()
            .with_context(|| format!("impossible de lancer l'étape {name}"))?;
        if !status.success() {
            bail!("l'étape {name} a échoué ({status})");
        }
    }
    say("[*] couches");
    layers::run(root)?;
    say("[*] catalogue des comportements");
    behaviors::run(root)?;
    say("[*] types TypeScript du contrat et du protocole");
    types::run(root, types::Mode::Check)?;
    say("[*] version unique");
    version::run(root, version::Mode::Check)?;
    say("[*] extension");
    extension(root)
}

/// Extension : types, construction et tests Deno (ignorée, avec un avertissement, tant que ses
/// dépendances npm ne sont pas installées).
fn extension(root: &Path) -> Result<()> {
    let dir = root.join("extension");
    if !dir.join("node_modules").is_dir() {
        say("[!] extension ignorée : lancer `npm ci --ignore-scripts` dans extension/");
        return Ok(());
    }
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let steps: [(&str, &[&str]); 3] = [
        (npm, &["run", "check"]),
        (npm, &["run", "build"]),
        ("deno", &["test", "--allow-read", "tests/"]),
    ];
    for (program, args) in steps {
        let status = Command::new(program)
            .args(args)
            .current_dir(&dir)
            .status()
            .with_context(|| format!("impossible de lancer {program}"))?;
        if !status.success() {
            bail!(
                "extension : `{program} {}` a échoué ({status})",
                args.join(" ")
            );
        }
    }
    Ok(())
}
