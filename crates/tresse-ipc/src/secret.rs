//! Secret local de 32 octets aléatoires, lisible par l'utilisateur seul (ADR-0006) : il prouve aux
//! deux bouts du canal qu'ils appartiennent au même compte.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use crate::IpcError;

/// Taille du secret.
pub const SECRET_LEN: usize = 32;

/// Secret partagé par l'application et l'hôte natif ; ne s'affiche jamais.
pub struct Secret([u8; SECRET_LEN]);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(masqué)")
    }
}

impl Secret {
    /// Secret de l'application : relu s'il existe, créé sinon (droits 0600 sous Unix). Deux
    /// créations simultanées ne s'écrasent pas : la seconde relit celui de la première.
    pub fn load_or_create(path: &Path) -> Result<Self, IpcError> {
        if let Some(dir) = path.parent() {
            create_private_dir(dir)?;
        }
        match Self::load(path) {
            Err(IpcError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
            other => return other,
        }
        let mut bytes = [0_u8; SECRET_LEN];
        getrandom::fill(&mut bytes).map_err(|_| IpcError::Secret)?;
        match private_file(path) {
            Ok(mut file) => {
                file.write_all(&bytes)?;
                file.sync_all()?;
                Ok(Self(bytes))
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Self::load(path),
            Err(error) => Err(error.into()),
        }
    }

    /// Secret existant (hôte natif : il ne le crée jamais).
    pub fn load(path: &Path) -> Result<Self, IpcError> {
        let mut file = std::fs::File::open(path)?;
        let mut bytes = [0_u8; SECRET_LEN];
        file.read_exact(&mut bytes).map_err(|_| IpcError::Secret)?;
        // Un octet de plus : ce n'est pas notre fichier.
        if file.read(&mut [0_u8; 1])? != 0 {
            return Err(IpcError::Secret);
        }
        Ok(Self(bytes))
    }

    /// Secret donné (tests).
    pub const fn from_bytes(bytes: [u8; SECRET_LEN]) -> Self {
        Self(bytes)
    }

    pub(crate) const fn key(&self) -> &[u8; SECRET_LEN] {
        &self.0
    }
}

/// Dossier réservé à l'utilisateur (0700 sous Unix).
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

fn private_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::{SECRET_LEN, Secret};

    #[test]
    fn a_secret_is_created_once_then_reread_and_never_shown() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("donnees").join("canal.secret");
        let first = Secret::load_or_create(&path).unwrap();
        let again = Secret::load_or_create(&path).unwrap();
        assert_eq!(first.key(), again.key());
        assert_eq!(std::fs::read(&path).unwrap().len(), SECRET_LEN);
        assert_eq!(format!("{first:?}"), "Secret(masqué)");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let dir_mode = std::fs::metadata(path.parent().unwrap())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(dir_mode & 0o777, 0o700);
        }
        // Fichier d'une autre taille : refusé.
        std::fs::write(&path, [1_u8; SECRET_LEN + 1]).unwrap();
        assert!(Secret::load(&path).is_err());
    }
}
