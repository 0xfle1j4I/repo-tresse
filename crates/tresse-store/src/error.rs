//! Erreurs de la base d'état (une seule énumération pour la crate, section 6.2).

use std::path::PathBuf;

/// Erreur de la base d'état. Interne : l'interface reçoit un message générique, jamais ce texte.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// Erreur `SQLite`.
    #[error("base d'état : erreur SQLite")]
    Sqlite(rusqlite::Error),
    /// Erreur de fichier (création du dossier, mise de côté d'une base abîmée).
    #[error("base d'état : erreur de fichier")]
    Io(std::io::Error),
    /// Disque plein (la base partage souvent le disque des téléchargements) : dit tel quel, pour
    /// que l'utilisateur sache quoi faire (chaos, T8.6).
    #[error("le disque est plein : libérez de la place, puis reprenez le téléchargement")]
    DiskFull,
    /// Base créée par une version plus récente de Tresse : rien n'y est écrit.
    #[error("base d'état créée par une version plus récente (schéma {found}, connu {known})")]
    NewerSchema {
        /// Version trouvée.
        found: i64,
        /// Version connue de ce programme.
        known: i64,
    },
    /// Base abîmée qui n'a pas pu être mise de côté : rien n'est écrasé.
    #[error("base d'état abîmée, impossible à mettre de côté : {path}")]
    CannotSetAside {
        /// Fichier concerné.
        path: PathBuf,
    },
    /// Chemin qui n'est pas en UTF-8 : impossible à enregistrer tel quel.
    #[error("chemin non enregistrable (pas en UTF-8)")]
    NonUtf8Path,
    /// Valeur trop grande pour la base (au-delà de `i64::MAX`).
    #[error("valeur trop grande pour la base")]
    ValueTooLarge,
    /// Fichier d'IDM-REA de plus de 50 Mio : non importé.
    #[error("fichier d'import trop gros : {path}")]
    ImportTooLarge {
        /// Fichier concerné.
        path: PathBuf,
    },
    /// File de commandes pleine : réessayer plus tard.
    #[error("base d'état occupée")]
    Busy,
    /// L'acteur de la base est arrêté.
    #[error("base d'état fermée")]
    Closed,
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
            Self::DiskFull
        } else {
            Self::Sqlite(error)
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        if error.kind() == std::io::ErrorKind::StorageFull {
            Self::DiskFull
        } else {
            Self::Io(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StoreError;

    #[test]
    fn a_full_disk_is_named_as_such() {
        let full = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
            None,
        );
        assert!(matches!(StoreError::from(full), StoreError::DiskFull));
        let io = std::io::Error::from(std::io::ErrorKind::StorageFull);
        assert!(matches!(StoreError::from(io), StoreError::DiskFull));
        assert!(
            StoreError::DiskFull
                .to_string()
                .contains("disque est plein")
        );
        let other = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
            None,
        );
        assert!(matches!(StoreError::from(other), StoreError::Sqlite(_)));
    }
}
