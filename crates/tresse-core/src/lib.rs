//! Domaine de Tresse, sans entrée-sortie.
//!
//! Rôle (phase 1) : les types qui portent les règles (`HttpUrl`, `FileName`, `SegmentPlan`,
//! `ConnectionCount`...), la machine à états d'un téléchargement, les politiques pures (plan et
//! découpage des segments, reprises, noms de fichiers, catégories) et les messages d'erreur en
//! français destinés à l'utilisateur.
//!
//! Invariants d'architecture :
//! - aucune dépendance d'I/O (ni Tokio, ni reqwest, ni rusqlite) : `cargo xtask check-layers` ;
//! - aucune panique sur une donnée externe : constructeurs qui renvoient `Result`.
//!
//! Fait (T1.1) : les types de la section 3.4, sauf `RetryPolicy` (T1.4) et `Settings` (T1.5).
//!
//! Référence : `docs/03-methodologie.md`, sections 3.4 et 3.5.

mod bytes;
pub mod content_disposition;
mod error;
mod failure;
mod file_name;
mod http_url;
mod id;
mod kind;
mod limits;
pub mod messages;
mod retry;
mod save_dir;
mod segments;
mod settings;
mod sorting;
mod state;
pub mod text;

pub use bytes::{ByteCount, ByteRange};
pub use error::CoreError;
pub use failure::{ErrorKind, Failure, ObservedError};
pub use file_name::FileName;
pub use http_url::{HttpUrl, RedactedUrl};
pub use id::DownloadId;
pub use kind::{Category, Compatibility, DownloadKind, MediaOptions, MediaQuality, Subtitles};
pub use limits::{ConnectionCount, SpeedLimit};
pub use retry::{RetryDecision, RetryPolicy};
pub use save_dir::SaveDir;
pub use segments::{RangeSupport, Segment, SegmentPlan};
pub use settings::{
    ConcurrentDownloads, CookieBrowser, Cookies, Machine, Normalized, RawSettings, SettingField,
    Settings, Theme,
};
pub use sorting::{Sorting, category_from_names, save_dir_for};
pub use state::{DownloadEvent, DownloadState, RetryAt, TransferState};
