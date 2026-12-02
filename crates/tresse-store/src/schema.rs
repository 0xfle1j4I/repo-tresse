//! Schéma de la base et migrations numérotées (`PRAGMA user_version`, ADR-0003).

use rusqlite::Connection;

use crate::StoreError;

/// Version du schéma que ce programme sait lire et écrire.
pub const SCHEMA_VERSION: i64 = 1;

/// Migrations, dans l'ordre : la n-ième fait passer de la version n-1 à n.
const MIGRATIONS: &[&str] = &[
    // Version 1.
    "
    CREATE TABLE downloads (
        id TEXT PRIMARY KEY NOT NULL,
        url TEXT NOT NULL,
        page_url TEXT,
        file_name TEXT,
        save_dir TEXT NOT NULL,
        category TEXT NOT NULL,
        kind TEXT NOT NULL,
        state TEXT NOT NULL,
        retry_at INTEGER,
        failure_kind TEXT,
        failure_message TEXT,
        failure_detail TEXT,
        total_bytes INTEGER,
        downloaded_bytes INTEGER NOT NULL DEFAULT 0,
        ranges INTEGER NOT NULL DEFAULT 0,
        etag TEXT,
        last_modified TEXT,
        attempts INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        completed_at INTEGER,
        partial_file TEXT,
        sort_root TEXT
    ) STRICT;
    CREATE TABLE segments (
        download_id TEXT NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
        idx INTEGER NOT NULL,
        start INTEGER NOT NULL,
        end_inclusive INTEGER NOT NULL,
        downloaded INTEGER NOT NULL,
        PRIMARY KEY (download_id, idx)
    ) STRICT;
    CREATE TABLE media_options (
        download_id TEXT PRIMARY KEY NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
        quality TEXT NOT NULL,
        compatibility TEXT NOT NULL,
        subtitles TEXT NOT NULL,
        title TEXT
    ) STRICT;
    CREATE TABLE settings (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) STRICT;
    CREATE TABLE meta (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) STRICT;
    ",
];

/// Réglages de connexion de l'ADR-0003.
pub(crate) fn configure(conn: &Connection) -> Result<(), StoreError> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// Applique les migrations manquantes, chacune dans sa transaction ; refuse une base plus récente.
pub(crate) fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(StoreError::NewerSchema {
            found: current,
            known: SCHEMA_VERSION,
        });
    }
    for (version, sql) in (1_i64..).zip(MIGRATIONS) {
        if version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{MIGRATIONS, SCHEMA_VERSION, configure, migrate};
    use crate::StoreError;

    #[test]
    fn a_new_base_reaches_the_current_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        migrate(&mut conn).unwrap();
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(usize::try_from(SCHEMA_VERSION).unwrap(), MIGRATIONS.len());
        // Une seconde ouverture ne refait rien.
        migrate(&mut conn).unwrap();
    }

    #[test]
    fn a_base_from_a_newer_version_is_refused() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        assert!(matches!(
            migrate(&mut conn),
            Err(StoreError::NewerSchema { found, known }) if found == SCHEMA_VERSION + 1 && known == SCHEMA_VERSION
        ));
    }
}
