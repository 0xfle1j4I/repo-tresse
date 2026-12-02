//! Fichiers de travail laissés par yt-dlp (MED-20) : flux séparés (`.f137.mp4`), morceaux
//! (`.part`, `.part-Frag3`), état de reprise (`.ytdl`), fichiers temporaires de fusion (`.temp.mp4`),
//! sous-titres ou miniature non intégrés.
//!
//! Tous portent le nom technique du téléchargement ([`crate::arguments::work_stem`]), propre à
//! lui : les retirer ne touche jamais un fichier de l'utilisateur, ni le fichier final, renommé dès
//! la fin du téléchargement.

use std::fs;
use std::io;
use std::path::Path;

/// Entrées lues au plus dans un dossier (un dossier Téléchargements peut être très grand).
const MAX_SCANNED: usize = 100_000;

/// Fichiers de travail d'un téléchargement : fichiers ordinaires (jamais un lien symbolique ni un
/// dossier) dont le nom commence par `<stem>.`.
pub fn work_files(dir: &Path, stem: &str) -> io::Result<Vec<std::path::PathBuf>> {
    let prefix = format!("{stem}.");
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)?.take(MAX_SCANNED) {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(&prefix) {
            continue;
        }
        // `file_type` ne suit pas les liens symboliques.
        if entry.file_type().is_ok_and(|kind| kind.is_file()) {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Supprime les fichiers de travail ; renvoie le nombre de fichiers supprimés. Un dossier absent
/// n'est pas une erreur ; un fichier encore ouvert ailleurs reste en place.
pub fn remove_work_files(dir: &Path, stem: &str) -> usize {
    let Ok(files) = work_files(dir, stem) else {
        return 0;
    };
    files
        .into_iter()
        .filter(|path| fs::remove_file(path).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::remove_work_files;

    const STEM: &str = "tresse-8111111111111111";

    #[test]
    fn med_20_removing_a_media_download_deletes_only_yt_dlp_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let leftovers = [
            "tresse-8111111111111111.f137.mp4",
            "tresse-8111111111111111.f140.m4a.part",
            "tresse-8111111111111111.mp4.ytdl",
            "tresse-8111111111111111.temp.mp4",
            "tresse-8111111111111111.f251.webm.part-Frag3",
            "tresse-8111111111111111.fr.vtt",
        ];
        let kept = [
            "Clip.mp4",
            "Clip (1).mp4",
            "tresse-9222222222222222.f137.mp4",
            "tresse-8111111111111111",
            "Clip.notes.txt",
        ];
        for name in leftovers.iter().chain(&kept) {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        fs::create_dir(dir.path().join("tresse-8111111111111111.dossier")).unwrap();

        assert_eq!(remove_work_files(dir.path(), STEM), leftovers.len());

        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        let mut expected: Vec<String> = kept.iter().map(|n| (*n).to_owned()).collect();
        expected.push("tresse-8111111111111111.dossier".to_owned());
        expected.sort();
        assert_eq!(left, expected);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_never_followed_nor_removed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("precieux.mp4");
        fs::write(&target, "x").unwrap();
        let link = dir.path().join(format!("{STEM}.mp4"));
        std::os::unix::fs::symlink(&target, &link).unwrap();

        assert_eq!(
            super::work_files(dir.path(), STEM).unwrap(),
            [] as [std::path::PathBuf; 0]
        );
        assert_eq!(remove_work_files(dir.path(), STEM), 0);
        assert!(target.exists());
        assert!(link.symlink_metadata().is_ok());
    }

    #[test]
    fn a_missing_directory_removes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(remove_work_files(&dir.path().join("absent"), STEM), 0);
    }
}
