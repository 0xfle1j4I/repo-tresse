//! Dossier d'enregistrement d'un téléchargement.

use std::path::{Component, Path, PathBuf};

use crate::{CoreError, FileName};

/// Dossier où ranger un fichier : chemin absolu, sans composant `..`, sans octet nul, borné.
///
/// Le domaine ne vérifie pas que le dossier existe (aucune entrée-sortie) : le moteur le crée ou
/// signale l'erreur au moment d'écrire.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SaveDir(PathBuf);

impl SaveDir {
    /// Longueur maximale du chemin, en octets (`PATH_MAX` de Linux).
    pub const MAX_LEN: usize = 4096;

    /// Valide un chemin de dossier.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, CoreError> {
        let path = path.into();
        let bytes = path.as_os_str().as_encoded_bytes();
        if bytes.len() > Self::MAX_LEN {
            return Err(CoreError::SaveDirTooLong {
                len: bytes.len(),
                max: Self::MAX_LEN,
            });
        }
        if bytes.contains(&0) {
            return Err(CoreError::SaveDirNulByte);
        }
        if !path.is_absolute() {
            return Err(CoreError::SaveDirNotAbsolute);
        }
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(CoreError::SaveDirHasParent);
        }
        Ok(Self(path))
    }

    /// Le chemin.
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// Sous-dossier `name` (un nom de fichier valide) ; refusé si le chemin devient trop long.
    pub fn child(&self, name: &FileName) -> Result<Self, CoreError> {
        Self::new(self.0.join(name.as_str()))
    }
}

impl AsRef<Path> for SaveDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::SaveDir;
    use crate::CoreError;

    #[test]
    fn accepts_an_absolute_directory_on_this_system() {
        let temp = std::env::temp_dir();
        assert_eq!(SaveDir::new(temp.clone()).unwrap().as_path(), temp);
        let nested = temp.join("Tresse").join("T\u{e9}l\u{e9}chargements");
        assert!(SaveDir::new(nested).is_ok());
    }

    #[test]
    fn refuses_relative_paths() {
        for path in ["", "T\u{e9}l\u{e9}chargements", "./Tresse", "../Tresse"] {
            assert!(SaveDir::new(path).is_err(), "{path:?}");
        }
        assert_eq!(SaveDir::new("Tresse"), Err(CoreError::SaveDirNotAbsolute));
    }

    #[test]
    fn refuses_parent_components_in_an_absolute_path() {
        let path = std::env::temp_dir().join("Tresse").join("..").join("autre");
        assert_eq!(SaveDir::new(path), Err(CoreError::SaveDirHasParent));
    }

    #[test]
    fn refuses_a_nul_byte_and_a_path_longer_than_the_limit() {
        let mut nul = std::env::temp_dir().into_os_string();
        nul.push("/a\u{0}b");
        assert_eq!(SaveDir::new(nul), Err(CoreError::SaveDirNulByte));

        // Le dossier temporaire finit par un séparateur sous Windows, pas sous Linux : on mesure.
        let base = std::env::temp_dir();
        let overhead = base.join("a").as_os_str().len() - 1;
        let at_limit: PathBuf = base.join("a".repeat(SaveDir::MAX_LEN - overhead));
        assert_eq!(at_limit.as_os_str().len(), SaveDir::MAX_LEN);
        assert!(SaveDir::new(at_limit.clone()).is_ok());
        let mut over = at_limit.into_os_string();
        over.push("a");
        assert!(matches!(
            SaveDir::new(over),
            Err(CoreError::SaveDirTooLong { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unix_examples() {
        assert!(SaveDir::new("/home/exemple/T\u{e9}l\u{e9}chargements/Tresse").is_ok());
        assert_eq!(
            SaveDir::new("/home/exemple/../root"),
            Err(CoreError::SaveDirHasParent)
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_examples() {
        assert!(SaveDir::new(r"C:\Users\exemple\Downloads\Tresse").is_ok());
        assert!(SaveDir::new(r"\\serveur\partage\Tresse").is_ok());
        // Relatif au dossier courant du lecteur : refusé.
        assert_eq!(
            SaveDir::new(r"C:Tresse"),
            Err(CoreError::SaveDirNotAbsolute)
        );
        assert_eq!(
            SaveDir::new(r"C:\Users\..\Windows"),
            Err(CoreError::SaveDirHasParent)
        );
    }
}
