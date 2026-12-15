//! Contrat entre le backend et le frontend de Tresse (`docs/06-contrat-backend-frontend.md`).
//!
//! Types échangés avec l'interface, sérialisés en JSON camelCase et exportés en TypeScript
//! (`cargo xtask types`). Ces types sont distincts du domaine : le domaine peut évoluer sans casser
//! l'interface, et le service fait la conversion.
//!
//! Invariants :
//! - aucune dépendance interne ni d'I/O (`cargo xtask check-layers`) ;
//! - tout changement incompatible incrémente [`API_VERSION`] et passe par une PR relue par les deux
//!   côtés (ADR-0013) ;
//! - les requêtes venues de l'interface refusent les champs inconnus.

mod events;
mod media;
mod requests;
mod settings;
mod snapshot;

use std::path::Path;

pub use events::{BackendEvent, CaptureSource, LinkItem, WindowPayload};
pub use media::{
    AnalysisScope, Compatibility, MediaInfo, MediaOptions, MediaQuality, PlaylistEntry,
    PlaylistInfo, QualitiesByFormat, QualityChoice, Subtitles,
};
pub use requests::{
    AddMediaRequest, AddRequest, Affected, AnalyzeRequest, AvailableUpdate, CheckUpdateRequest,
    ClassifyRequest, ClassifyResult, ConfirmRequest, FindByAddressRequest, FoundDownload,
    FoundDownloads, IdRequest, LinkKind, ListFilter, ListPage, ListRequest, MAX_FIND_ADDRESSES,
    MissingFiles, MoveRequest, OpenConfirmation, OpenFileRequest, OpenFolderRequest,
    OpenWindowRequest, RemoveFiles, RemoveRequest, Schedule, ScheduleRequest, SimulateRequest,
    SimulatedRequest, StartMode, StatusFilter, UpdateSettingsRequest, UpdateStatus, WindowKind,
};
pub use settings::{
    AppInfo, BackendMode, BrowserFamily, BrowserStatus, CookieBrowser, ExtensionSetup,
    ExtensionSetupRequest, ImportSummary, InstalledBrowser, Platform, Settings, ThemePreference,
    ToolState, ToolStatus, ToolsStatus,
};
pub use snapshot::{
    ApiError, Category, DownloadId, DownloadKind, DownloadSnapshot, DownloadStatus, ErrorCode,
    Failure, FailureKind, ProgressTick, SegmentSnapshot,
};

/// Version du contrat. 0 tant que le contrat est un brouillon ; passera à 1 avec la v1 de Tresse.
pub const API_VERSION: u32 = 0;

/// Écrit les fichiers TypeScript de tous les types du contrat dans `out_dir`.
///
/// Les entiers de 64 bits sont exportés en `number` : les tailles restent sous 2^53 octets.
pub fn export_typescript(out_dir: &Path) -> Result<(), ts_rs::ExportError> {
    use ts_rs::TS;
    let cfg = ts_rs::Config::new()
        .with_large_int("number")
        .with_out_dir(out_dir);
    BackendEvent::export_all(&cfg)?;
    WindowPayload::export_all(&cfg)?;
    AppInfo::export_all(&cfg)?;
    ApiError::export_all(&cfg)?;
    ListRequest::export_all(&cfg)?;
    ListPage::export_all(&cfg)?;
    AddRequest::export_all(&cfg)?;
    AddMediaRequest::export_all(&cfg)?;
    AnalyzeRequest::export_all(&cfg)?;
    MediaInfo::export_all(&cfg)?;
    ClassifyRequest::export_all(&cfg)?;
    ClassifyResult::export_all(&cfg)?;
    IdRequest::export_all(&cfg)?;
    RemoveRequest::export_all(&cfg)?;
    ConfirmRequest::export_all(&cfg)?;
    MoveRequest::export_all(&cfg)?;
    OpenFolderRequest::export_all(&cfg)?;
    Affected::export_all(&cfg)?;
    MissingFiles::export_all(&cfg)?;
    FindByAddressRequest::export_all(&cfg)?;
    FoundDownloads::export_all(&cfg)?;
    ScheduleRequest::export_all(&cfg)?;
    Schedule::export_all(&cfg)?;
    CheckUpdateRequest::export_all(&cfg)?;
    UpdateStatus::export_all(&cfg)?;
    UpdateSettingsRequest::export_all(&cfg)?;
    ToolsStatus::export_all(&cfg)?;
    BrowserStatus::export_all(&cfg)?;
    InstalledBrowser::export_all(&cfg)?;
    ExtensionSetupRequest::export_all(&cfg)?;
    ExtensionSetup::export_all(&cfg)?;
    SimulateRequest::export_all(&cfg)?;
    OpenWindowRequest::export_all(&cfg)?;
    OpenFileRequest::export_all(&cfg)?;
    Ok(())
}
