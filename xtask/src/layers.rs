//! Contrôle du graphe de dépendances du workspace (ADR-0001, méthodologie 3.3).
//!
//! Chaque crate a une règle : les crates du workspace dont elle peut dépendre, et les crates
//! externes qui lui sont interdites (par exemple aucune I/O dans `tresse-core`). Une crate absente
//! des règles est une erreur : ajouter une crate oblige à décider de sa place.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// Nature d'une dépendance déclarée dans un `Cargo.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepKind {
    /// `[dependencies]`
    Normal,
    /// `[dev-dependencies]` (tests seulement)
    Dev,
    /// `[build-dependencies]`
    Build,
}

/// Une dépendance déclarée par une crate du workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    /// Nom de la crate dépendue.
    pub name: String,
    /// Section où elle est déclarée.
    pub kind: DepKind,
    /// Vrai pour une crate du workspace (dépendance par chemin).
    pub internal: bool,
}

/// Une crate du workspace et ses dépendances déclarées.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// Nom de la crate.
    pub name: String,
    /// Dépendances déclarées.
    pub deps: Vec<Dep>,
}

struct Rule {
    name: &'static str,
    internal: &'static [&'static str],
    forbidden: &'static [&'static str],
}

/// Crates d'entrée-sortie, interdites dans les couches pures.
const IO_CRATES: &[&str] = &["tokio", "reqwest", "hyper", "rusqlite", "tauri"];
const NO_UI: &[&str] = &["tauri"];

const RULES: &[Rule] = &[
    Rule {
        name: "tresse-core",
        internal: &[],
        forbidden: IO_CRATES,
    },
    Rule {
        name: "tresse-api",
        internal: &[],
        forbidden: IO_CRATES,
    },
    Rule {
        name: "tresse-engine",
        internal: &["tresse-core"],
        forbidden: &["rusqlite", "tauri"],
    },
    Rule {
        name: "tresse-store",
        internal: &["tresse-core"],
        forbidden: &["reqwest", "hyper", "tauri"],
    },
    Rule {
        name: "tresse-media",
        internal: &["tresse-core", "tresse-engine"],
        forbidden: &["rusqlite", "tauri"],
    },
    Rule {
        name: "tresse-ipc",
        internal: &[],
        forbidden: &["reqwest", "hyper", "rusqlite", "tauri"],
    },
    Rule {
        name: "tresse-sys",
        internal: &["tresse-core"],
        forbidden: &["reqwest", "hyper", "rusqlite", "tauri"],
    },
    Rule {
        name: "tresse-service",
        internal: &[
            "tresse-core",
            "tresse-api",
            "tresse-engine",
            "tresse-store",
            "tresse-media",
            "tresse-ipc",
            "tresse-sys",
        ],
        forbidden: NO_UI,
    },
    Rule {
        name: "tresse-testkit",
        internal: &["tresse-core"],
        forbidden: NO_UI,
    },
    Rule {
        name: "tresse-host",
        internal: &["tresse-ipc"],
        forbidden: IO_CRATES,
    },
    Rule {
        name: "tresse-cli",
        internal: &["tresse-core", "tresse-api", "tresse-service"],
        forbidden: NO_UI,
    },
    // Le frontend (responsable : l'auteur d'IDM-REA) ne parle qu'au service et au contrat.
    Rule {
        name: "tresse-desktop",
        internal: &["tresse-api", "tresse-service", "tresse-ipc", "tresse-sys"],
        forbidden: &["reqwest", "hyper", "rusqlite"],
    },
    Rule {
        name: "xtask",
        // Export TypeScript du contrat et du protocole du navigateur (ADR-0008, ADR-0010) ;
        // manifeste des outils vidéo, relu par tresse-media avant d'être écrit (ADR-0007).
        internal: &["tresse-api", "tresse-ipc", "tresse-media"],
        forbidden: &[],
    },
];

/// Lit `cargo metadata` et refuse toute arête du graphe contraire aux règles.
pub fn run(root: &Path) -> Result<()> {
    let output = Command::new(super::cargo())
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root)
        .output()
        .context("impossible de lancer cargo metadata")?;
    if !output.status.success() {
        bail!(
            "cargo metadata a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let packages = parse_metadata(&String::from_utf8_lossy(&output.stdout))?;
    let problems = violations(&packages);
    if problems.is_empty() {
        super::say(&format!(
            "[+] couches : {} crates conformes",
            packages.len()
        ));
        return Ok(());
    }
    for problem in &problems {
        super::say(&format!("[x] {problem}"));
    }
    bail!("{} violation(s) des règles de couches", problems.len())
}

/// Extrait les crates membres du workspace et leurs dépendances de la sortie JSON de
/// `cargo metadata --format-version 1 --no-deps`.
pub fn parse_metadata(json: &str) -> Result<Vec<Package>> {
    let root: Value = serde_json::from_str(json).context("sortie de cargo metadata illisible")?;
    let members: Vec<&str> = root
        .get("workspace_members")
        .and_then(Value::as_array)
        .context("champ workspace_members absent")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let packages = root
        .get("packages")
        .and_then(Value::as_array)
        .context("champ packages absent")?;

    let mut out = Vec::new();
    for package in packages {
        let id = package
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !members.contains(&id) {
            continue;
        }
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .context("crate sans nom dans cargo metadata")?
            .to_owned();
        let deps = package
            .get("dependencies")
            .and_then(Value::as_array)
            .map(|deps| deps.iter().filter_map(parse_dep).collect())
            .unwrap_or_default();
        out.push(Package { name, deps });
    }
    Ok(out)
}

fn parse_dep(dep: &Value) -> Option<Dep> {
    let name = dep.get("name")?.as_str()?.to_owned();
    let kind = match dep.get("kind").and_then(Value::as_str) {
        Some("dev") => DepKind::Dev,
        Some("build") => DepKind::Build,
        _ => DepKind::Normal,
    };
    let internal = dep.get("path").is_some_and(|path| !path.is_null());
    Some(Dep {
        name,
        kind,
        internal,
    })
}

/// Liste lisible des violations (vide si tout est conforme).
pub fn violations(packages: &[Package]) -> Vec<String> {
    let mut out = Vec::new();
    for package in packages {
        let Some(rule) = RULES.iter().find(|rule| rule.name == package.name) else {
            out.push(format!(
                "{} : crate sans règle de couche (ajouter une règle dans xtask/src/layers.rs et une ADR)",
                package.name
            ));
            continue;
        };
        for dep in &package.deps {
            let name = dep.name.as_str();
            if dep.internal {
                let allowed = rule.internal.contains(&name)
                    || (dep.kind == DepKind::Dev && name == "tresse-testkit");
                if !allowed {
                    out.push(format!(
                        "{} -> {name} : dépendance interne non autorisée",
                        package.name
                    ));
                }
            } else if dep.kind != DepKind::Dev && rule.forbidden.contains(&name) {
                out.push(format!(
                    "{} -> {name} : crate interdite dans cette couche",
                    package.name
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dep(name: &str, kind: DepKind, internal: bool) -> Dep {
        Dep {
            name: name.to_owned(),
            kind,
            internal,
        }
    }

    fn package(name: &str, deps: Vec<Dep>) -> Package {
        Package {
            name: name.to_owned(),
            deps,
        }
    }

    #[test]
    fn io_crate_in_core_is_refused() {
        let problems = violations(&[package(
            "tresse-core",
            vec![dep("tokio", DepKind::Normal, false)],
        )]);
        assert_eq!(
            problems,
            vec!["tresse-core -> tokio : crate interdite dans cette couche"]
        );
    }

    #[test]
    fn io_crate_as_dev_dependency_of_core_is_allowed() {
        let problems = violations(&[package(
            "tresse-core",
            vec![dep("tokio", DepKind::Dev, false)],
        )]);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn upward_internal_dependency_is_refused() {
        let problems = violations(&[package(
            "tresse-engine",
            vec![dep("tresse-service", DepKind::Normal, true)],
        )]);
        assert_eq!(
            problems,
            vec!["tresse-engine -> tresse-service : dépendance interne non autorisée"]
        );
    }

    #[test]
    fn testkit_is_allowed_only_as_dev_dependency() {
        let as_dev = violations(&[package(
            "tresse-engine",
            vec![dep("tresse-testkit", DepKind::Dev, true)],
        )]);
        let as_normal = violations(&[package(
            "tresse-engine",
            vec![dep("tresse-testkit", DepKind::Normal, true)],
        )]);
        assert!(as_dev.is_empty(), "{as_dev:?}");
        assert_eq!(as_normal.len(), 1);
    }

    #[test]
    fn native_host_may_only_use_ipc() {
        let ok = violations(&[package(
            "tresse-host",
            vec![dep("tresse-ipc", DepKind::Normal, true)],
        )]);
        let ko = violations(&[package(
            "tresse-host",
            vec![dep("tresse-service", DepKind::Normal, true)],
        )]);
        assert!(ok.is_empty(), "{ok:?}");
        assert_eq!(ko.len(), 1);
    }

    #[test]
    fn crate_without_rule_is_reported() {
        let problems = violations(&[package("tresse-inconnue", vec![])]);
        assert_eq!(problems.len(), 1);
        assert!(
            problems
                .iter()
                .all(|p| p.starts_with("tresse-inconnue : crate sans règle"))
        );
    }

    #[test]
    fn metadata_keeps_only_workspace_members_and_reads_dependency_kinds() {
        let json = r#"{
          "workspace_members": ["path+file:///r/crates/a#tresse-core@0.1.0"],
          "packages": [
            {"id": "path+file:///r/crates/a#tresse-core@0.1.0", "name": "tresse-core", "dependencies": [
              {"name": "serde", "kind": null},
              {"name": "tresse-testkit", "kind": "dev", "path": "/r/crates/tresse-testkit"},
              {"name": "cc", "kind": "build"}
            ]},
            {"id": "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0", "name": "serde", "dependencies": []}
          ]
        }"#;
        let packages = parse_metadata(json).unwrap();
        assert_eq!(
            packages,
            vec![package(
                "tresse-core",
                vec![
                    dep("serde", DepKind::Normal, false),
                    dep("tresse-testkit", DepKind::Dev, true),
                    dep("cc", DepKind::Build, false),
                ]
            )]
        );
    }

    #[test]
    fn unreadable_metadata_is_an_error() {
        assert!(parse_metadata("pas du json").is_err());
        assert!(parse_metadata(r#"{"packages": []}"#).is_err());
    }
}
