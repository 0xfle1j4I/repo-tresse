//! Version unique (refonte, tâche 24) : `Cargo.toml` (`[workspace.package]`) fait foi.
//!
//! - `cargo xtask version` : affiche la version.
//! - `cargo xtask version X.Y.Z` (ou `X.Y.Z-beta.N`, version de test) : l'écrit dans tous les
//!   fichiers qui la portent et date son titre dans le CHANGELOG.
//! - `cargo xtask version --check` : refuse tout écart (CI).
//!
//! Formes dérivées : le manifeste de l'extension n'accepte que des nombres (`X.Y.Z`) ; le `pkgver`
//! d'Arch refuse le tiret (`X.Y.Zbeta.N`, que pacman classe avant `X.Y.Z`), l'étiquette Git va dans
//! `_tag`.

use std::fmt;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

/// Ce que demande la ligne de commande.
pub enum Mode {
    Show,
    Check,
    Set(Version),
}

/// `X.Y.Z` ou `X.Y.Z-beta.N` (N >= 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    beta: Option<u64>,
}

impl Version {
    pub fn parse(text: &str) -> Result<Self> {
        let (core, beta) = match text.split_once('-') {
            Some((core, pre)) => {
                let n = pre.strip_prefix("beta.").with_context(|| {
                    format!("{text:?} : seules les formes X.Y.Z et X.Y.Z-beta.N sont acceptées")
                })?;
                (core, Some(number(n)?))
            }
            None => (text, None),
        };
        let parts: Vec<&str> = core.split('.').collect();
        let [major, minor, patch] = parts.as_slice() else {
            bail!("{text:?} : trois nombres attendus (X.Y.Z)");
        };
        ensure!(
            beta != Some(0),
            "{text:?} : les versions de test commencent à beta.1"
        );
        Ok(Self {
            major: number(major)?,
            minor: number(minor)?,
            patch: number(patch)?,
            beta,
        })
    }

    /// `X.Y.Z` (manifeste de l'extension).
    fn core(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    /// `pkgver` d'Arch.
    fn arch(&self) -> String {
        match self.beta {
            Some(n) => format!("{}beta.{n}", self.core()),
            None => self.core(),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.core())?;
        match self.beta {
            Some(n) => write!(f, "-beta.{n}"),
            None => Ok(()),
        }
    }
}

/// Nombre décimal sans zéro de tête (`0` permis).
fn number(text: &str) -> Result<u64> {
    ensure!(
        !text.is_empty()
            && text.bytes().all(|b| b.is_ascii_digit())
            && (text == "0" || !text.starts_with('0')),
        "{text:?} n'est pas un nombre de version"
    );
    text.parse()
        .with_context(|| format!("{text:?} : nombre trop grand"))
}

/// Fichier qui porte la version, et sous quelle forme.
#[derive(Clone, Copy)]
enum Kind {
    /// `version = "..."` de `[workspace.package]`, et la version exigée des crates du dépôt dans
    /// `[workspace.dependencies]` (`cargo deny` refuse une dépendance de chemin sans version ; une
    /// exigence `0.1.0` refuserait `0.2.0` comme `0.2.0-beta.1`).
    CargoToml,
    /// Membres du dépôt (paquets sans `source`), sauf ceux qui gardent leur propre version.
    CargoLock { own: &'static [&'static str] },
    /// Clé `version` en tête du document.
    Json,
    /// Clé `version` en tête et `packages[""].version`.
    PackageLock,
    /// Manifeste d'extension : nombres seulement.
    Manifest,
    /// `pkgver`, `_tag` (et `pkgrel` remis à 1).
    Pkgbuild,
    /// Un titre `## <version>` (écrit sous `## Non publié`).
    Changelog,
}

const FILES: [(&str, Kind); 11] = [
    ("Cargo.toml", Kind::CargoToml),
    ("Cargo.lock", Kind::CargoLock { own: &[] }),
    // Le paquet des cibles de fuzzing a son propre espace de travail et sa version (0.0.0).
    (
        "fuzz/Cargo.lock",
        Kind::CargoLock {
            own: &["tresse-fuzz"],
        },
    ),
    ("apps/tresse-desktop/src-tauri/tauri.conf.json", Kind::Json),
    ("apps/tresse-desktop/ui/package.json", Kind::Json),
    (
        "apps/tresse-desktop/ui/package-lock.json",
        Kind::PackageLock,
    ),
    ("extension/package.json", Kind::Json),
    ("extension/package-lock.json", Kind::PackageLock),
    ("extension/static/manifest.json", Kind::Manifest),
    ("packaging/arch/PKGBUILD", Kind::Pkgbuild),
    ("CHANGELOG.md", Kind::Changelog),
];

pub fn run(root: &Path, mode: Mode) -> Result<()> {
    let current = Version::parse(&cargo_version(&read(root, "Cargo.toml")?)?)?;
    match mode {
        Mode::Show => {
            // Sur la sortie standard (donnée lisible par un script) ; sortie fermée : rien à faire.
            let _ = writeln!(std::io::stdout().lock(), "{current}");
            Ok(())
        }
        Mode::Check => check(root, &current),
        Mode::Set(next) => {
            // Date UTC, comme `update-tools`.
            let today = jiff::Timestamp::now().strftime("%Y-%m-%d").to_string();
            for (path, kind) in FILES {
                let text = read(root, path)?;
                let written = write(kind, &text, &current, &next, &today)
                    .with_context(|| format!("{path} : écriture de la version"))?;
                if written != text {
                    std::fs::write(root.join(path), written)
                        .with_context(|| format!("{path} : écriture impossible"))?;
                }
            }
            check(root, &next)?;
            crate::say(&format!(
                "[+] version {next} écrite partout ; relire CHANGELOG.md"
            ));
            Ok(())
        }
    }
}

fn check(root: &Path, expected: &Version) -> Result<()> {
    let mut gaps = Vec::new();
    for (path, kind) in FILES {
        let text = read(root, path)?;
        if let Err(err) = verify(kind, &text, expected) {
            gaps.push(format!("{path} : {err:#}"));
        }
    }
    ensure!(
        gaps.is_empty(),
        "versions en écart avec Cargo.toml ({expected}) ; corriger par `cargo xtask version \
         {expected}` :\n  {}",
        gaps.join("\n  ")
    );
    crate::say(&format!("[+] version {expected} partout"));
    Ok(())
}

fn read(root: &Path, path: &str) -> Result<String> {
    std::fs::read_to_string(root.join(path)).with_context(|| format!("{path} illisible"))
}

/// Vérifie qu'un fichier porte `expected` sous sa forme.
fn verify(kind: Kind, text: &str, expected: &Version) -> Result<()> {
    let full = expected.to_string();
    match kind {
        Kind::CargoToml => {
            same(&cargo_version(text)?, &full)?;
            let internal = internal_requirements(text);
            ensure!(
                !internal.is_empty(),
                "aucune crate du dépôt dans [workspace.dependencies]"
            );
            for (name, version) in internal {
                ensure!(
                    version == full,
                    "{name} exigée en {version}, {full} attendu"
                );
            }
            Ok(())
        }
        Kind::CargoLock { own } => {
            let members: Vec<_> = lock_members(text)
                .into_iter()
                .filter(|(name, _)| !own.contains(&name.as_str()))
                .collect();
            ensure!(!members.is_empty(), "aucun paquet du dépôt");
            for (name, version) in members {
                ensure!(version == full, "{name} en {version}, {full} attendu");
            }
            Ok(())
        }
        Kind::Json => same(&json_text(text, &["version"])?, &full),
        Kind::PackageLock => {
            same(&json_text(text, &["version"])?, &full)?;
            same(&json_text(text, &["packages", "", "version"])?, &full)
        }
        Kind::Manifest => same(&json_text(text, &["version"])?, &expected.core()),
        Kind::Pkgbuild => {
            same(&assignment(text, "pkgver")?, &expected.arch())?;
            same(&assignment(text, "_tag")?, &format!("v{full}"))
        }
        Kind::Changelog => {
            ensure!(
                changelog_has(text, &full),
                "aucun titre \"## {full} - ...\""
            );
            Ok(())
        }
    }
}

fn same(found: &str, expected: &str) -> Result<()> {
    ensure!(found == expected, "{found} au lieu de {expected}");
    Ok(())
}

/// Écrit `next` dans `text` (qui porte `current`) ; le résultat est relu par `verify`.
fn write(kind: Kind, text: &str, current: &Version, next: &Version, today: &str) -> Result<String> {
    let (old, new) = (current.to_string(), next.to_string());
    let written = match kind {
        Kind::CargoToml => replace_internal_requirements(&replace_cargo_version(text, &new)?, &new),
        Kind::CargoLock { .. } => replace_lock_members(text, &old, &new),
        Kind::Json => replace_json(text, &json_text(text, &["version"])?, &new, 1)?,
        Kind::PackageLock => replace_json(text, &json_text(text, &["version"])?, &new, 2)?,
        Kind::Manifest => replace_json(text, &json_text(text, &["version"])?, &next.core(), 1)?,
        Kind::Pkgbuild => {
            let changed = assignment(text, "pkgver")? != next.arch();
            let mut out = replace_assignment(text, "pkgver", &next.arch())?;
            out = replace_assignment(&out, "_tag", &format!("v{new}"))?;
            if changed {
                out = replace_assignment(&out, "pkgrel", "1")?;
            }
            out
        }
        Kind::Changelog => date_changelog(text, next, today)?,
    };
    verify(kind, &written, next)?;
    Ok(written)
}

/// `version` de `[workspace.package]`.
fn cargo_version(text: &str) -> Result<String> {
    let (_, line) = cargo_version_line(text)?;
    Ok(quoted(line)
        .context("version de Cargo.toml mal formée")?
        .to_owned())
}

/// Position (début de ligne) et contenu de la ligne `version = "..."` de `[workspace.package]`.
fn cargo_version_line(text: &str) -> Result<(usize, &str)> {
    let mut offset = 0;
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == "[workspace.package]";
        } else if inside && trimmed.starts_with("version") && trimmed.contains('=') {
            return Ok((offset, line));
        }
        offset += line.len();
    }
    bail!("pas de version dans [workspace.package]")
}

fn replace_cargo_version(text: &str, new: &str) -> Result<String> {
    let (start, line) = cargo_version_line(text)?;
    let (before, rest) = text
        .split_at_checked(start)
        .context("position hors du texte")?;
    let after = rest
        .strip_prefix(line)
        .context("ligne de version introuvable")?;
    let end = if line.ends_with('\n') { "\n" } else { "" };
    Ok(format!("{before}version = \"{new}\"{end}{after}"))
}

/// Crates du dépôt (`path = "crates/..."`) de `[workspace.dependencies]` et leur version exigée.
fn internal_requirements(text: &str) -> Vec<(String, String)> {
    internal_lines(text)
        .filter_map(|line| {
            let name = line.split_once('=')?.0.trim().to_owned();
            let version = quoted(line.split_once("version =")?.1)?.to_owned();
            Some((name, version))
        })
        .collect()
}

fn internal_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut inside = false;
    text.lines().filter(move |line| {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == "[workspace.dependencies]";
            return false;
        }
        inside && trimmed.contains("path = \"crates/") && trimmed.contains("version =")
    })
}

fn replace_internal_requirements(text: &str, new: &str) -> String {
    let internal: Vec<&str> = internal_lines(text).collect();
    text.split_inclusive('\n')
        .map(|line| {
            let bare = line.trim_end_matches('\n');
            match (internal.contains(&bare), bare.split_once("version = \"")) {
                (true, Some((head, rest))) => {
                    let tail = rest.split_once('"').map_or("", |(_, tail)| tail);
                    let end = if line.ends_with('\n') { "\n" } else { "" };
                    format!("{head}version = \"{new}\"{tail}{end}")
                }
                _ => line.to_owned(),
            }
        })
        .collect()
}

/// Texte entre les premiers guillemets d'une ligne.
fn quoted(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once('"')?;
    rest.split_once('"').map(|(inside, _)| inside)
}

/// Paquets sans `source` (membres du dépôt) : nom et version.
fn lock_members(text: &str) -> Vec<(String, String)> {
    text.split("[[package]]")
        .filter(|block| !block.contains("\nsource = "))
        .filter_map(|block| {
            let name = block.lines().find_map(|l| l.strip_prefix("name = "))?;
            let version = block.lines().find_map(|l| l.strip_prefix("version = "))?;
            Some((quoted(name)?.to_owned(), quoted(version)?.to_owned()))
        })
        .collect()
}

fn replace_lock_members(text: &str, old: &str, new: &str) -> String {
    let from = format!("\nversion = \"{old}\"\n");
    let to = format!("\nversion = \"{new}\"\n");
    text.split_inclusive("[[package]]")
        .map(|block| {
            if block.contains("\nsource = ") {
                block.to_owned()
            } else {
                block.replacen(&from, &to, 1)
            }
        })
        .collect()
}

/// Chaîne au bout de `keys` dans un document JSON.
fn json_text(text: &str, keys: &[&str]) -> Result<String> {
    let mut value: &Value = &serde_json::from_str(text).context("JSON illisible")?;
    for key in keys {
        value = value
            .get(key)
            .with_context(|| format!("clé {key:?} absente"))?;
    }
    value
        .as_str()
        .map(str::to_owned)
        .with_context(|| format!("{keys:?} n'est pas une chaîne"))
}

/// Remplace les `count` premiers `"version": "<old>"` (la forme du fichier est gardée).
fn replace_json(text: &str, old: &str, new: &str, count: usize) -> Result<String> {
    let from = format!("\"version\": \"{old}\"");
    ensure!(
        text.matches(&from).count() >= count,
        "{from} absent ou incomplet"
    );
    Ok(text.replacen(&from, &format!("\"version\": \"{new}\""), count))
}

/// Valeur d'une affectation shell `nom=valeur` en début de ligne.
fn assignment(text: &str, name: &str) -> Result<String> {
    let prefix = format!("{name}=");
    text.lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(str::to_owned)
        .with_context(|| format!("pas de ligne {prefix}"))
}

fn replace_assignment(text: &str, name: &str, value: &str) -> Result<String> {
    let prefix = format!("{name}=");
    let mut found = false;
    let out = text
        .split_inclusive('\n')
        .map(|line| {
            if !found && line.starts_with(&prefix) {
                found = true;
                let end = if line.ends_with('\n') { "\n" } else { "" };
                format!("{prefix}{value}{end}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    ensure!(found, "pas de ligne {prefix}");
    Ok(out)
}

const UNRELEASED: &str = "## Non publié\n";

fn changelog_has(text: &str, version: &str) -> bool {
    text.lines()
        .any(|line| line.starts_with(&format!("## {version} - ")))
}

/// Les entrées de `## Non publié` passent sous `## X.Y.Z - date` ; une section vide reste en tête.
fn date_changelog(text: &str, next: &Version, today: &str) -> Result<String> {
    let full = next.to_string();
    if changelog_has(text, &full) {
        return Ok(text.to_owned());
    }
    ensure!(
        text.contains(UNRELEASED),
        "pas de section \"## Non publié\""
    );
    let note = if next.beta.is_some() {
        " (version de test)"
    } else {
        ""
    };
    Ok(text.replacen(
        UNRELEASED,
        &format!("{UNRELEASED}\n## {full} - {today}{note}\n"),
        1,
    ))
}

#[cfg(test)]
mod tests {
    use super::{Kind, Version, verify, write};

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn only_plain_and_beta_versions_are_accepted() {
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        assert_eq!(v("0.2.0-beta.4").to_string(), "0.2.0-beta.4");
        for bad in [
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.x",
            "1.2.3-rc.1",
            "1.2.3-beta.0",
            "1.2.3-beta.",
            "",
            " 1.2.3",
        ] {
            assert!(Version::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn derived_forms_fit_the_extension_and_arch() {
        let beta = v("0.2.0-beta.3");
        assert_eq!(beta.core(), "0.2.0");
        assert_eq!(beta.arch(), "0.2.0beta.3");
        assert_eq!(v("0.2.0").arch(), "0.2.0");
    }

    #[test]
    fn every_kind_is_rewritten_then_checked() {
        let (old, new) = (v("0.1.1"), v("0.2.0-beta.1"));
        let cases = [
            (
                Kind::CargoToml,
                "[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2024\"\nversion = \"0.1.1\"\n\n[workspace.dependencies]\nversion = \"9\"\nserde = { version = \"1\" }\ntresse-core = { path = \"crates/tresse-core\", version = \"0.1.0\" }\n",
            ),
            (
                Kind::CargoLock { own: &[] },
                "version = 4\n\n[[package]]\nname = \"serde\"\nversion = \"0.1.1\"\nsource = \"registry+https://x\"\n\n[[package]]\nname = \"tresse-core\"\nversion = \"0.1.1\"\n",
            ),
            (
                Kind::Json,
                "{\n  \"name\": \"t\",\n  \"version\": \"0.1.1\"\n}\n",
            ),
            (
                Kind::PackageLock,
                "{\n  \"name\": \"t\",\n  \"version\": \"0.1.1\",\n  \"packages\": {\n    \"\": {\n      \"version\": \"0.1.1\"\n    },\n    \"node_modules/x\": {\n      \"version\": \"0.1.1\"\n    }\n  }\n}\n",
            ),
            (
                Kind::Manifest,
                "{\n  \"manifest_version\": 3,\n  \"version\": \"0.1.1\",\n  \"minimum_chrome_version\": \"123\"\n}\n",
            ),
            (
                Kind::Pkgbuild,
                "pkgname=tresse\npkgver=0.1.1\npkgrel=3\n_tag=v0.1.1\n",
            ),
            (
                Kind::Changelog,
                "# Journal\n\n## Non publié\n\n### Ajouté\n- x\n\n## 0.1.1 - 2026-12-02\n",
            ),
        ];
        for (kind, text) in cases {
            let written = write(kind, text, &old, &new, "2026-12-15").unwrap();
            verify(kind, &written, &new).unwrap();
            assert!(verify(kind, text, &new).is_err());
        }
    }

    #[test]
    fn rewrites_touch_only_the_version() {
        let (old, new) = (v("0.1.1"), v("0.2.0"));
        let manifest = "[workspace.package]\nversion = \"0.1.1\"\n\n[workspace.dependencies]\nserde = { version = \"0.1.1\" }\ntresse-core = { path = \"crates/tresse-core\", version = \"0.1.0\", features = [\"x\"] }\n\n[profile.release]\nversion = \"0.1.1\"\n";
        assert_eq!(
            write(Kind::CargoToml, manifest, &old, &new, "d").unwrap(),
            "[workspace.package]\nversion = \"0.2.0\"\n\n[workspace.dependencies]\nserde = { version = \"0.1.1\" }\ntresse-core = { path = \"crates/tresse-core\", version = \"0.2.0\", features = [\"x\"] }\n\n[profile.release]\nversion = \"0.1.1\"\n"
        );
        let lock = "[[package]]\nname = \"serde\"\nversion = \"0.1.1\"\nsource = \"registry+https://x\"\n\n[[package]]\nname = \"tresse-core\"\nversion = \"0.1.1\"\n";
        assert_eq!(
            write(Kind::CargoLock { own: &[] }, lock, &old, &new, "d").unwrap(),
            lock.replacen(
                "name = \"tresse-core\"\nversion = \"0.1.1\"",
                "name = \"tresse-core\"\nversion = \"0.2.0\"",
                1
            )
        );
        let npm = "{\n  \"version\": \"0.1.1\",\n  \"packages\": {\n    \"\": {\n      \"version\": \"0.1.1\"\n    },\n    \"node_modules/x\": {\n      \"version\": \"0.1.1\"\n    }\n  }\n}\n";
        let written = write(Kind::PackageLock, npm, &old, &new, "d").unwrap();
        assert_eq!(written.matches("0.1.1").count(), 1, "{written}");
        let pkgbuild = "pkgver=0.1.1\npkgrel=3\n_tag=v0.1.1\n";
        assert_eq!(
            write(Kind::Pkgbuild, pkgbuild, &old, &new, "d").unwrap(),
            "pkgver=0.2.0\npkgrel=1\n_tag=v0.2.0\n"
        );
        let changelog = "## Non publié\n\n### Ajouté\n- x\n";
        assert_eq!(
            write(Kind::Changelog, changelog, &old, &new, "2026-12-15").unwrap(),
            "## Non publié\n\n## 0.2.0 - 2026-12-15\n\n### Ajouté\n- x\n"
        );
    }
}
