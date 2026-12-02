//! Opérations bloquantes sur les fichiers, lancées sur `spawn_blocking` : déplacement d'un fichier
//! terminé (REL-10, REL-11), suppression d'un fichier partiel (REL-09), fichiers partiels orphelins
//! au démarrage (T3.5, jamais supprimés automatiquement).

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use tresse_core::{FileName, SaveDir};
use tresse_engine::reserve_name;

/// Fichiers lus au plus par dossier pour chercher les orphelins.
const MAX_SCANNED_ENTRIES: usize = 10_000;

/// Déplace le fichier terminé `from` vers `dir`, sous `name` ou un nom numéroté libre (le nom est
/// réservé sans jamais écraser un fichier, NEW-05). Renommage sur le même disque ; sinon copie,
/// synchronisation, puis suppression de l'original. Renvoie le chemin et le nom retenus.
pub(super) fn move_file(
    from: &Path,
    dir: &SaveDir,
    name: &FileName,
) -> io::Result<(PathBuf, FileName)> {
    if from.parent() == Some(dir.as_path())
        && from.file_name().and_then(|n| n.to_str()) == Some(name.as_str())
    {
        return Ok((from.to_path_buf(), name.clone()));
    }
    std::fs::create_dir_all(dir.as_path())?;
    let (target, chosen) =
        reserve_name(dir.as_path(), name).map_err(|error| io::Error::other(error.to_string()))?;
    let moved = match std::fs::rename(from, &target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_then_remove(from, &target)
        }
        Err(error) => Err(error),
    };
    if let Err(error) = moved {
        // La réservation est un fichier vide créé par nous : on le retire, l'original reste.
        let _ = std::fs::remove_file(&target);
        return Err(error);
    }
    Ok((target, chosen))
}

fn copy_then_remove(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::copy(from, to)?;
    std::fs::File::open(to)?.sync_all()?;
    std::fs::remove_file(from)
}

/// Supprime un fichier s'il existe encore.
pub(super) fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Fichiers `.part` des dossiers `dirs` qu'aucun téléchargement connu n'utilise.
pub(super) fn orphan_partials(dirs: &HashSet<PathBuf>, known: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut orphans = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.take(MAX_SCANNED_ENTRIES).flatten() {
            let path = entry.path();
            let partial = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("part"));
            if partial && !known.contains(&path) && path.is_file() {
                orphans.push(path);
            }
        }
    }
    orphans.sort();
    orphans
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{move_file, orphan_partials, remove_if_present};
    use tresse_core::{FileName, SaveDir};

    #[test]
    fn moving_never_overwrites_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.bin");
        std::fs::write(&source, b"nouveau").unwrap();
        let target_dir = SaveDir::new(dir.path().join("rangement")).unwrap();
        std::fs::create_dir_all(target_dir.as_path()).unwrap();
        std::fs::write(target_dir.as_path().join("b.bin"), b"ancien").unwrap();
        let (path, name) =
            move_file(&source, &target_dir, &FileName::new("b.bin").unwrap()).unwrap();
        assert_eq!(name.as_str(), "b (1).bin");
        assert_eq!(std::fs::read(path).unwrap(), b"nouveau");
        assert_eq!(
            std::fs::read(target_dir.as_path().join("b.bin")).unwrap(),
            b"ancien"
        );
        assert!(!source.exists());
    }

    #[test]
    fn moving_a_file_onto_itself_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.bin");
        std::fs::write(&source, b"x").unwrap();
        let same = SaveDir::new(dir.path()).unwrap();
        let (path, name) = move_file(&source, &same, &FileName::new("a.bin").unwrap()).unwrap();
        assert_eq!((path, name.as_str()), (source.clone(), "a.bin"));
        assert_eq!(std::fs::read(source).unwrap(), b"x");
    }

    #[test]
    fn orphans_are_listed_but_never_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let known = dir.path().join("connu.0123456789abcdef.part");
        let orphan = dir.path().join("perdu.fedcba9876543210.part");
        for path in [&known, &orphan] {
            std::fs::write(path, b"x").unwrap();
        }
        std::fs::write(dir.path().join("fini.zip"), b"x").unwrap();
        let dirs = HashSet::from([dir.path().to_path_buf()]);
        let found = orphan_partials(&dirs, &HashSet::from([known.clone()]));
        assert_eq!(found, vec![orphan.clone()]);
        assert!(orphan.exists() && known.exists());
        remove_if_present(&orphan).unwrap();
        remove_if_present(&orphan).unwrap();
        assert!(!orphan.exists());
    }
}
