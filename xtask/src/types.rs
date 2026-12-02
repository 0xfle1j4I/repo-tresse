//! Types TypeScript générés : contrat (`tresse-api`) pour l'interface, protocole du navigateur
//! (`tresse-ipc`) pour l'extension.
//!
//! `cargo xtask types` les écrit ; `cargo xtask types --check` les génère dans un dossier temporaire
//! et échoue s'ils diffèrent des fichiers commités (CI).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Dossier des types du contrat (interface), relatif à la racine du dépôt.
pub const GENERATED_DIR: &str = "apps/tresse-desktop/ui/src/lib/types/generated";
/// Dossier des types du protocole (extension).
pub const EXTENSION_DIR: &str = "extension/src/generated";

/// Génère les types ou vérifie qu'ils sont à jour, pour chaque dossier.
pub fn run(root: &Path, mode: Mode) -> Result<()> {
    run_one(root, GENERATED_DIR, export, mode)?;
    run_one(root, EXTENSION_DIR, export_protocol, mode)
}

fn run_one(root: &Path, dir_name: &str, export: fn(&Path) -> Result<()>, mode: Mode) -> Result<()> {
    let target = root.join(dir_name);
    match mode {
        Mode::Write => {
            if target.is_dir() {
                fs::remove_dir_all(&target)
                    .with_context(|| format!("nettoyage de {}", target.display()))?;
            }
            fs::create_dir_all(&target)?;
            export(&target)?;
            let count = read_ts_files(&target)?.len();
            super::say(&format!(
                "[+] types : {count} fichiers écrits dans {dir_name}"
            ));
            Ok(())
        }
        Mode::Check => {
            let scratch = std::env::temp_dir().join(format!("tresse-types-{}", std::process::id()));
            if scratch.is_dir() {
                fs::remove_dir_all(&scratch)?;
            }
            fs::create_dir_all(&scratch)?;
            let exported = export(&scratch);
            let result = exported.and_then(|()| {
                Ok(compare(
                    &read_ts_files(&scratch)?,
                    &read_ts_files(&target)?,
                    dir_name,
                ))
            });
            // Le dossier temporaire est retiré même en cas d'écart.
            let _ = fs::remove_dir_all(&scratch);
            let differences = result?;
            if differences.is_empty() {
                super::say(&format!("[+] types : {dir_name} à jour"));
                return Ok(());
            }
            for difference in &differences {
                super::say(&format!("[x] {difference}"));
            }
            bail!("types TypeScript périmés : lancer `cargo xtask types` et commiter le résultat")
        }
    }
}

/// Types du protocole du navigateur, pour l'extension.
fn export_protocol(dir: &Path) -> Result<()> {
    tresse_ipc::export_typescript(dir).context("export des types du protocole")
}

/// Types du contrat, plus la constante de version que l'interface compare au démarrage.
fn export(dir: &Path) -> Result<()> {
    tresse_api::export_typescript(dir).context("export des types TypeScript")?;
    let text = format!(
        "// Généré par `cargo xtask types` depuis `tresse_api::API_VERSION`. Ne pas modifier.\n\n\
         /** Version du contrat connue de cette interface (comparée à `getInfo().apiVersion`). */\n\
         export const API_VERSION = {};\n",
        tresse_api::API_VERSION
    );
    let path = dir.join("apiVersion.ts");
    fs::write(&path, text).with_context(|| format!("écriture de {}", path.display()))
}

/// Écrire les types ou seulement vérifier qu'ils sont à jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Régénère le dossier.
    Write,
    /// Compare sans rien écrire dans le dépôt.
    Check,
}

/// Contenu des fichiers `.ts` d'un dossier (absent : vide).
fn read_ts_files(dir: &Path) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    for entry in fs::read_dir(dir).with_context(|| format!("lecture de {}", dir.display()))? {
        let path: PathBuf = entry?.path();
        if path.extension().is_some_and(|ext| ext == "ts") {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .context("nom de fichier non UTF-8")?
                .to_owned();
            let text = fs::read_to_string(&path)
                .with_context(|| format!("lecture de {}", path.display()))?;
            // Fins de ligne normalisées : un poste Windows ne doit pas faire échouer la comparaison.
            files.insert(name, text.replace("\r\n", "\n"));
        }
    }
    Ok(files)
}

/// Écarts entre les fichiers attendus (générés) et présents (commités).
fn compare(
    expected: &BTreeMap<String, String>,
    actual: &BTreeMap<String, String>,
    dir_name: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    for (name, text) in expected {
        match actual.get(name) {
            None => out.push(format!("{name} manque dans {dir_name}")),
            Some(current) if current != text => out.push(format!("{name} est périmé")),
            Some(_) => {}
        }
    }
    for name in actual.keys() {
        if !expected.contains_key(name) {
            out.push(format!("{name} n'est plus généré : le supprimer"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()))
            .collect()
    }

    #[test]
    fn identical_folders_have_no_difference() {
        let a = files(&[("A.ts", "x"), ("B.ts", "y")]);
        assert_eq!(compare(&a, &a.clone(), "d"), Vec::<String>::new());
    }

    #[test]
    fn missing_stale_and_extra_files_are_all_reported() {
        let expected = files(&[("A.ts", "x"), ("B.ts", "nouveau")]);
        let actual = files(&[("B.ts", "ancien"), ("C.ts", "z")]);
        let differences = compare(&expected, &actual, "d");
        assert_eq!(differences.len(), 3, "{differences:?}");
        assert!(differences.iter().any(|d| d.starts_with("A.ts manque")));
        assert!(differences.iter().any(|d| d == "B.ts est périmé"));
        assert!(
            differences
                .iter()
                .any(|d| d.starts_with("C.ts n'est plus généré"))
        );
    }
}
