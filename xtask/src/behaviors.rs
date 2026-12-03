//! Contrôle du catalogue des comportements (`docs/04-comportements.md`) contre les tests.
//!
//! Convention : un test Rust qui prouve le comportement `ENG-04` s'appelle `eng_04_<description>` ;
//! un test Deno commence son titre par l'identifiant (`Deno.test("EXT-01 ...")`), comme une étape
//! d'un test de bout en bout (`t.step("UI-05 ...")`).
//!
//! Erreurs : un comportement marqué FAIT sans test, ou un test qui cite un identifiant absent du
//! catalogue. Avertissement : un test existe alors que le statut est encore A FAIRE ou EN COURS.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Chemin du catalogue, relatif à la racine du dépôt.
const CATALOG: &str = "docs/04-comportements.md";
/// Dossiers parcourus à la recherche de tests.
const SOURCE_DIRS: &[&str] = &["crates", "apps", "extension"];
/// Dossiers jamais parcourus (produits de compilation, dépendances).
const SKIPPED_DIRS: &[&str] = &["target", "node_modules", "dist", ".git"];
/// Taille maximale d'un fichier source lu (au-delà : ignoré et signalé).
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;

/// Statut d'un comportement dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// `A FAIRE`
    Todo,
    /// `EN COURS`
    InProgress,
    /// `FAIT`
    Done,
    /// `MODIFIE (ADR-...)` : changé volontairement.
    Modified,
    /// `REPORTE` : hors de la version en cours.
    Deferred,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Todo => "A FAIRE",
            Self::InProgress => "EN COURS",
            Self::Done => "FAIT",
            Self::Modified => "MODIFIE",
            Self::Deferred => "REPORTE",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        [
            ("A FAIRE", Self::Todo),
            ("EN COURS", Self::InProgress),
            ("FAIT", Self::Done),
            ("MODIFIE", Self::Modified),
            ("REPORTE", Self::Deferred),
        ]
        .into_iter()
        .find_map(|(prefix, status)| text.starts_with(prefix).then_some(status))
    }
}

/// Résultat de la comparaison catalogue / tests.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Nombre de comportements par statut.
    pub counts: BTreeMap<&'static str, usize>,
    /// Problèmes bloquants.
    pub errors: Vec<String>,
    /// Statuts à mettre à jour.
    pub warnings: Vec<String>,
}

/// Lance le contrôle sur le dépôt.
pub fn run(root: &Path) -> Result<()> {
    let catalog_path = root.join(CATALOG);
    let markdown = fs::read_to_string(&catalog_path)
        .with_context(|| format!("lecture de {}", catalog_path.display()))?;
    let catalog = parse_catalog(&markdown).map_err(|errors| anyhow::anyhow!(errors.join("\n")))?;

    let mut tested = BTreeSet::new();
    for dir in SOURCE_DIRS {
        for file in source_files(&root.join(dir))? {
            let size = fs::metadata(&file).map_or(0, |m| m.len());
            if size > MAX_SOURCE_BYTES {
                super::say(&format!("[!] {} ignoré : plus de 2 Mio", file.display()));
                continue;
            }
            let text = fs::read_to_string(&file)
                .with_context(|| format!("lecture de {}", file.display()))?;
            tested.extend(test_ids(&text));
        }
    }

    let report = compare(&catalog, &tested);
    let summary: Vec<String> = report
        .counts
        .iter()
        .map(|(label, n)| format!("{n} {label}"))
        .collect();
    super::say(&format!(
        "[+] catalogue : {} comportements ({}), {} identifiants cités par des tests",
        catalog.len(),
        summary.join(", "),
        tested.len()
    ));
    for warning in &report.warnings {
        super::say(&format!("[!] {warning}"));
    }
    for error in &report.errors {
        super::say(&format!("[x] {error}"));
    }
    if report.errors.is_empty() {
        Ok(())
    } else {
        bail!(
            "{} incohérence(s) entre le catalogue et les tests",
            report.errors.len()
        )
    }
}

/// Lit les lignes de tableau dont la première cellule est un identifiant (`ENG-01`) ; le statut est
/// la dernière cellule non vide. Renvoie toutes les erreurs d'un coup (statut inconnu, doublon).
pub fn parse_catalog(markdown: &str) -> Result<BTreeMap<String, Status>, Vec<String>> {
    let mut catalog = BTreeMap::new();
    let mut errors = Vec::new();
    for (index, line) in markdown.lines().enumerate() {
        let line_number = index + 1;
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = trimmed.split('|').map(str::trim).collect();
        let Some(id) = cells.get(1).copied().filter(|cell| is_behavior_id(cell)) else {
            continue;
        };
        let status_text = cells
            .iter()
            .rev()
            .copied()
            .find(|cell| !cell.is_empty())
            .unwrap_or_default();
        match Status::parse(status_text) {
            Some(status) => {
                if catalog.insert(id.to_owned(), status).is_some() {
                    errors.push(format!("ligne {line_number} : identifiant {id} en double"));
                }
            }
            None => errors.push(format!(
                "ligne {line_number} : statut inconnu {status_text:?} pour {id}"
            )),
        }
    }
    if errors.is_empty() {
        Ok(catalog)
    } else {
        Err(errors)
    }
}

/// Identifiant de comportement : 2 à 4 majuscules, un tiret, 2 chiffres (`ENG-01`, `NEW-24`).
pub fn is_behavior_id(text: &str) -> bool {
    text.split_once('-').is_some_and(|(prefix, number)| {
        (2..=4).contains(&prefix.len())
            && prefix.chars().all(|c| c.is_ascii_uppercase())
            && number.len() == 2
            && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// Identifiants cités par des tests : fonctions Rust `xxx_00_...`, tests et étapes Deno
/// `"XXX-00 ..."`, blocs Vitest de l'interface `describe('XXX-00 ...'` et `it('XXX-00 ...'`.
pub fn test_ids(source: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (position, _) in source.match_indices("fn ") {
        let Some(rest) = source.get(position + 3..) else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if let Some(id) = id_from_function_name(&name) {
            ids.insert(id);
        }
    }
    let titles = [
        "Deno.test(\"",
        "t.step(\"",
        "describe('",
        "describe(\"",
        "it('",
        "it(\"",
    ]
    .into_iter()
    .flat_map(|marker| source.match_indices(marker))
    // Début de mot seulement : `split('` ne contient pas un test `it('`.
    .filter(|(position, _)| {
        source
            .get(..*position)
            .and_then(|before| before.chars().next_back())
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
    });
    for (position, marker) in titles {
        let Some(rest) = source.get(position + marker.len()..) else {
            continue;
        };
        let candidate: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if is_behavior_id(&candidate) {
            ids.insert(candidate);
        }
    }
    ids
}

/// `eng_04_retries_dropped` -> `ENG-04` ; `None` si le nom ne suit pas la convention.
fn id_from_function_name(name: &str) -> Option<String> {
    let mut parts = name.splitn(3, '_');
    let prefix = parts.next()?;
    let number = parts.next()?;
    let description = parts.next()?;
    let id = format!("{}-{number}", prefix.to_ascii_uppercase());
    (prefix.chars().all(|c| c.is_ascii_lowercase())
        && !description.is_empty()
        && is_behavior_id(&id))
    .then_some(id)
}

/// Compare le catalogue aux identifiants trouvés dans les tests.
pub fn compare(catalog: &BTreeMap<String, Status>, tested: &BTreeSet<String>) -> Report {
    let mut report = Report::default();
    for (id, status) in catalog {
        *report.counts.entry(status.label()).or_default() += 1;
        let has_test = tested.contains(id);
        match status {
            Status::Done if !has_test => report
                .errors
                .push(format!("{id} est FAIT mais aucun test ne le cite")),
            Status::Todo | Status::InProgress if has_test => report.warnings.push(format!(
                "{id} a un test : mettre son statut à jour dans {CATALOG}"
            )),
            _ => {}
        }
    }
    for id in tested {
        if !catalog.contains_key(id) {
            report
                .errors
                .push(format!("un test cite {id}, absent du catalogue"));
        }
    }
    report
}

/// Fichiers `.rs` et `.ts` sous `dir` (absent : aucun fichier).
fn source_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in
            fs::read_dir(&current).with_context(|| format!("lecture de {}", current.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                let skipped = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| SKIPPED_DIRS.contains(&name));
                if !skipped {
                    pending.push(path);
                }
            } else if file_type.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext == "rs" || ext == "ts")
            {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
## 1. Moteur
| ID | Comportement | Test C# | Statut |
|---|---|---|---|
| ENG-01 | Plusieurs connexions | Downloads_file | FAIT |
| ENG-02 | Repli | Falls_back | A FAIRE |
| EXT-18 | Magnet | - | MODIFIE (ADR-0009) |
Texte libre qui cite ENG-03 sans être une ligne de tableau.
";

    #[test]
    fn catalog_rows_are_read_with_their_status() {
        let catalog = parse_catalog(SAMPLE).unwrap();
        assert_eq!(catalog.len(), 3);
        assert_eq!(catalog.get("ENG-01"), Some(&Status::Done));
        assert_eq!(catalog.get("ENG-02"), Some(&Status::Todo));
        assert_eq!(catalog.get("EXT-18"), Some(&Status::Modified));
    }

    #[test]
    fn unknown_status_and_duplicates_are_reported_together() {
        let markdown = "| ENG-01 | a | Bientôt |\n| ENG-02 | b | FAIT |\n| ENG-02 | c | FAIT |\n";
        let errors = parse_catalog(markdown).unwrap_err();
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(
            errors
                .iter()
                .any(|e| e.contains("statut inconnu") && e.contains("ENG-01"))
        );
        assert!(errors.iter().any(|e| e.contains("ENG-02 en double")));
    }

    #[test]
    fn behavior_ids_follow_the_convention() {
        for ok in ["ENG-01", "UI-14", "NEW-24", "BRWX-99"] {
            assert!(is_behavior_id(ok), "{ok}");
        }
        for ko in [
            "eng-01", "E-01", "ENGXX-01", "ENG-1", "ENG-001", "ENG01", "ENG-0a", "",
        ] {
            assert!(!is_behavior_id(ko), "{ko}");
        }
    }

    #[test]
    fn test_names_in_rust_deno_and_vitest_are_found() {
        let source = r#"
            #[test]
            fn eng_04_retries_dropped_connections() {}
            #[tokio::test]
            async fn rel_07_pausing_cancels_the_planned_retry() {}
            await t.step("UI-05 : filtres", async () => {});
            fn helper_without_id() {}
            fn eng_05() {}
            Deno.test("EXT-01 capture les types de fichiers de la liste", () => {});
            Deno.test("capture sans identifiant", () => {});
            describe('NEW-26 : sélection par groupe', () => {});
            it("NEW-25 : fichiers absents", () => {});
            it('inverse la sélection', () => {});
            split('NEW-27 hors d un test');
        "#;
        let ids: Vec<String> = test_ids(source).into_iter().collect();
        assert_eq!(
            ids,
            vec!["ENG-04", "EXT-01", "NEW-25", "NEW-26", "REL-07", "UI-05"]
        );
    }

    #[test]
    fn done_without_test_and_unknown_test_ids_are_errors() {
        let catalog = parse_catalog(SAMPLE).unwrap();
        let tested: BTreeSet<String> = ["ENG-02", "ZZZ-01"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let report = compare(&catalog, &tested);
        assert_eq!(
            report.errors,
            vec![
                "ENG-01 est FAIT mais aucun test ne le cite".to_owned(),
                "un test cite ZZZ-01, absent du catalogue".to_owned(),
            ]
        );
        assert_eq!(report.warnings.len(), 1);
        assert!(
            report
                .warnings
                .iter()
                .all(|w| w.starts_with("ENG-02 a un test"))
        );
        assert_eq!(report.counts.get("FAIT"), Some(&1));
        assert_eq!(report.counts.get("A FAIRE"), Some(&1));
        assert_eq!(report.counts.get("MODIFIE"), Some(&1));
    }
}
