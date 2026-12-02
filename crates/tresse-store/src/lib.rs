//! État persistant de Tresse.
//!
//! Rôle (phase 1) : base `SQLite` (WAL, `synchronous=FULL`) possédée par un acteur sur un fil dédié,
//! migrations numérotées, vérification au démarrage, import des fichiers d'IDM-REA (sans cookies).
//!
//! Invariants : une base abîmée est mise de côté et signalée, jamais écrasée en silence (NEW-17) ;
//! une entrée illisible est ignorée et signalée sans bloquer le démarrage (NEW-18).
//!
//! Référence : ADR-0003.

mod actor;
mod db;
mod error;
mod import;
mod records;
mod schema;
mod text;

pub use actor::{FLUSH_EVERY, Opened, Store, StoreHandle};
pub use db::{LoadedDownloads, LoadedSettings, OpenReport};
pub use error::StoreError;
pub use import::{IdmImport, ImportReport, MAX_IMPORT_FILE, import_idm_rea, parse_idm_rea};
pub use records::{Anomaly, Progress, StoredDownload, Validators};
pub use schema::SCHEMA_VERSION;
