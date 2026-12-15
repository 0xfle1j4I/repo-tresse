//! Réglages (T1.5) : modèle validé, valeurs par défaut d'IDM-REA, lecture tolérante (SET-01) et
//! validation stricte des changements demandés par l'interface.
//!
//! Le domaine ne lit pas le disque : ce que la machine sait (dossier Téléchargements, existence
//! d'un dossier) lui est passé par [`Machine`].

use std::path::Path;

use crate::{
    Compatibility, ConnectionCount, CoreError, FileName, MediaQuality, RetryPolicy, SaveDir,
    Sorting, SpeedLimit, Subtitles,
};

/// Téléchargements simultanés : de 1 à 10, 3 par défaut (IDM-REA).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConcurrentDownloads(u8);

impl ConcurrentDownloads {
    /// Minimum.
    pub const MIN: u8 = 1;
    /// Maximum.
    pub const MAX: u8 = 10;
    /// Valeur par défaut.
    pub const DEFAULT: Self = Self(3);

    /// Valide un nombre de téléchargements simultanés.
    pub const fn new(count: u8) -> Option<Self> {
        if count >= Self::MIN && count <= Self::MAX {
            Some(Self(count))
        } else {
            None
        }
    }

    /// Valeur.
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Navigateur dont yt-dlp lit les cookies (vidéos qui exigent une connexion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CookieBrowser {
    /// Firefox.
    Firefox,
    /// Chrome.
    Chrome,
    /// Edge.
    Edge,
    /// Brave.
    Brave,
    /// Opera.
    Opera,
    /// Vivaldi.
    Vivaldi,
}

/// Thème de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Theme {
    /// Celui du système.
    #[default]
    System,
    /// Clair.
    Light,
    /// Sombre.
    Dark,
}

/// Source des cookies des vidéos, telle que lue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cookies {
    /// Aucun cookie (choix explicite).
    None,
    /// Cookies de ce navigateur.
    From(CookieBrowser),
}

/// Réglages validés.
#[expect(
    clippy::struct_excessive_bools,
    reason = "interrupteurs indépendants de l'interface ; une énumération par réglage n'apporterait rien"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Téléchargements simultanés.
    pub concurrent_downloads: ConcurrentDownloads,
    /// Connexions par téléchargement.
    pub connections_per_download: ConnectionCount,
    /// Limite de vitesse globale.
    pub speed_limit: SpeedLimit,
    /// Dossier principal.
    pub main_folder: SaveDir,
    /// Rangement par catégorie.
    pub sorting: Sorting,
    /// Qualité vidéo proposée.
    pub media_quality: MediaQuality,
    /// Format vidéo proposé.
    pub media_compatibility: Compatibility,
    /// Sous-titres proposés.
    pub media_subtitles: Subtitles,
    /// Vidéos d'une playlist rangées dans un sous-dossier.
    pub playlist_subfolder: bool,
    /// Cookies d'un navigateur pour les vidéos ; aucun par défaut.
    pub cookies_from_browser: Option<CookieBrowser>,
    /// Propose de télécharger les adresses copiées.
    pub monitor_clipboard: bool,
    /// Relance d'elle-même un téléchargement interrompu par une erreur passagère.
    pub auto_retry: bool,
    /// Politique de reprise (nombre d'échecs sans progrès tolérés).
    pub retry: RetryPolicy,
    /// Commence le transfert pendant que la fenêtre de capture attend.
    pub start_before_confirmation: bool,
    /// Fenêtre de suivi pour un téléchargement lancé seul.
    pub show_progress_window: bool,
    /// Fenêtre "Téléchargement terminé".
    pub show_completed_window: bool,
    /// Alerte d'échec.
    pub show_failure_window: bool,
    /// Démarre avec la session, dans la zone de notification (T7.4) ; non par défaut.
    pub start_with_system: bool,
    /// Note l'adresse d'origine des fichiers terminés (Linux : attributs étendus, NEW-07) ; non par
    /// défaut.
    pub record_origin_url: bool,
    /// Cherche une nouvelle version une fois par jour au plus (NEW-29) ; oui par défaut.
    pub check_updates: bool,
    /// Propose aussi les versions de test ; non par défaut.
    pub test_versions: bool,
    /// Thème.
    pub theme: Theme,
}

/// Réglages tels que lus (base, import d'IDM-REA, interface), avant validation : un champ absent
/// ou illisible vaut `None`. Les nombres sont larges pour accepter une valeur hors bornes et la
/// signaler au lieu d'échouer à la lecture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawSettings {
    /// Téléchargements simultanés.
    pub concurrent_downloads: Option<i64>,
    /// Connexions par téléchargement.
    pub connections_per_download: Option<i64>,
    /// Limite en octets par seconde (0 = illimitée).
    pub speed_limit_bytes_per_second: Option<i64>,
    /// Dossier principal.
    pub main_folder: Option<String>,
    /// Rangement par catégorie.
    pub sort_by_category: Option<bool>,
    /// Qualité vidéo.
    pub media_quality: Option<MediaQuality>,
    /// Format vidéo.
    pub media_compatibility: Option<Compatibility>,
    /// Sous-titres.
    pub media_subtitles: Option<Subtitles>,
    /// Sous-dossier des playlists.
    pub playlist_subfolder: Option<bool>,
    /// Cookies des vidéos.
    pub cookies: Option<Cookies>,
    /// Surveillance du presse-papiers.
    pub monitor_clipboard: Option<bool>,
    /// Démarrage avec le système.
    pub start_with_system: Option<bool>,
    /// Adresse d'origine des fichiers.
    pub record_origin_url: Option<bool>,
    /// Recherche des nouvelles versions.
    pub check_updates: Option<bool>,
    /// Versions de test.
    pub test_versions: Option<bool>,
    /// Relance automatique.
    pub auto_retry: Option<bool>,
    /// Échecs sans progrès tolérés.
    pub max_retries: Option<i64>,
    /// Démarrage avant confirmation.
    pub start_before_confirmation: Option<bool>,
    /// Fenêtre de suivi.
    pub show_progress_window: Option<bool>,
    /// Fenêtre de fin.
    pub show_completed_window: Option<bool>,
    /// Alerte d'échec.
    pub show_failure_window: Option<bool>,
    /// Thème.
    pub theme: Option<Theme>,
}

/// Réglage désigné dans un refus ou une correction (nom du champ dans le contrat).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingField {
    /// `maxConcurrentDownloads`
    ConcurrentDownloads,
    /// `connectionsPerDownload`
    ConnectionsPerDownload,
    /// `speedLimitBytesPerSecond`
    SpeedLimit,
    /// `defaultSaveDirectory`
    MainFolder,
    /// `sortByCategory`
    SortByCategory,
    /// `mediaQuality`
    MediaQuality,
    /// `mediaCompatibility`
    MediaCompatibility,
    /// `mediaSubtitles`
    MediaSubtitles,
    /// `playlistSubfolder`
    PlaylistSubfolder,
    /// `cookiesFromBrowser`
    CookiesFromBrowser,
    /// `monitorClipboard`
    MonitorClipboard,
    /// `startWithSystem`
    StartWithSystem,
    /// `recordOriginUrl`
    RecordOriginUrl,
    /// `checkUpdates`
    CheckUpdates,
    /// `testVersions`
    TestVersions,
    /// `autoRetry`
    AutoRetry,
    /// `maxRetries`
    MaxRetries,
    /// `startBeforeConfirmation`
    StartBeforeConfirmation,
    /// `showProgressWindow`
    ShowProgressWindow,
    /// `showCompletedWindow`
    ShowCompletedWindow,
    /// `showFailureWindow`
    ShowFailureWindow,
    /// `theme`
    Theme,
}

impl SettingField {
    /// Nom du champ dans le contrat (`docs/06-contrat-backend-frontend.md`).
    pub const fn contract_name(self) -> &'static str {
        match self {
            Self::ConcurrentDownloads => "maxConcurrentDownloads",
            Self::ConnectionsPerDownload => "connectionsPerDownload",
            Self::SpeedLimit => "speedLimitBytesPerSecond",
            Self::MainFolder => "defaultSaveDirectory",
            Self::SortByCategory => "sortByCategory",
            Self::MediaQuality => "mediaQuality",
            Self::MediaCompatibility => "mediaCompatibility",
            Self::MediaSubtitles => "mediaSubtitles",
            Self::PlaylistSubfolder => "playlistSubfolder",
            Self::CookiesFromBrowser => "cookiesFromBrowser",
            Self::MonitorClipboard => "monitorClipboard",
            Self::StartWithSystem => "startWithSystem",
            Self::RecordOriginUrl => "recordOriginUrl",
            Self::CheckUpdates => "checkUpdates",
            Self::TestVersions => "testVersions",
            Self::AutoRetry => "autoRetry",
            Self::MaxRetries => "maxRetries",
            Self::StartBeforeConfirmation => "startBeforeConfirmation",
            Self::ShowProgressWindow => "showProgressWindow",
            Self::ShowCompletedWindow => "showCompletedWindow",
            Self::ShowFailureWindow => "showFailureWindow",
            Self::Theme => "theme",
        }
    }
}

/// Ce que la machine sait, fourni par l'appelant (le domaine ne lit pas le disque).
pub struct Machine<'a> {
    /// Dossier Téléchargements de l'utilisateur sur cette machine.
    pub user_downloads: &'a SaveDir,
    /// Le dossier existe-t-il ici ?
    pub folder_exists: &'a dyn Fn(&Path) -> bool,
}

impl std::fmt::Debug for Machine<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Machine")
            .field("user_downloads", self.user_downloads)
            .finish_non_exhaustive()
    }
}

/// Réglages lus de façon tolérante, avec la liste des champs remplacés par leur valeur par défaut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Normalized {
    /// Réglages utilisables.
    pub settings: Settings,
    /// Champs illisibles, hors bornes ou inutilisables ici (à journaliser).
    pub corrected: Vec<SettingField>,
}

impl Settings {
    /// Version du schéma enregistré ; une version plus récente est lue de façon tolérante.
    pub const SCHEMA_VERSION: u32 = 1;
    /// Nom du dossier principal dans les Téléchargements de l'utilisateur.
    pub const MAIN_FOLDER_NAME: &'static str = "Tresse";

    /// Réglages par défaut (ceux d'IDM-REA), dossier principal `Téléchargements/Tresse`.
    pub fn defaults(user_downloads: &SaveDir) -> Self {
        Self {
            concurrent_downloads: ConcurrentDownloads::DEFAULT,
            connections_per_download: ConnectionCount::DEFAULT,
            speed_limit: SpeedLimit::Unlimited,
            main_folder: default_main_folder(user_downloads),
            sorting: Sorting::ByCategory,
            media_quality: MediaQuality::Best,
            media_compatibility: Compatibility::Compatible,
            media_subtitles: Subtitles::None,
            playlist_subfolder: true,
            cookies_from_browser: None,
            monitor_clipboard: true,
            auto_retry: true,
            retry: RetryPolicy::default(),
            start_before_confirmation: true,
            show_progress_window: true,
            show_completed_window: true,
            show_failure_window: true,
            start_with_system: false,
            record_origin_url: false,
            check_updates: true,
            test_versions: false,
            theme: Theme::System,
        }
    }

    /// Lecture tolérante (démarrage, import) : chaque champ absent, hors bornes ou inutilisable sur
    /// cette machine prend sa valeur par défaut, et les champs invalides sont signalés ; rien
    /// n'échoue. Un dossier principal venu d'une autre machine (ni lui ni son parent n'existe ici)
    /// est remplacé par `Téléchargements/Tresse` (SET-01).
    pub fn normalize(raw: &RawSettings, machine: &Machine<'_>) -> Normalized {
        let d = Self::defaults(machine.user_downloads);
        let mut fix = Corrections::default();
        let main_folder = read(raw.main_folder.as_deref(), |folder| {
            SaveDir::new(folder)
                .ok()
                .filter(|dir| is_usable(dir, machine.folder_exists))
        });
        let settings = Self {
            concurrent_downloads: fix.pick(
                read(raw.concurrent_downloads, concurrent_downloads),
                SettingField::ConcurrentDownloads,
                d.concurrent_downloads,
            ),
            connections_per_download: fix.pick(
                read(raw.connections_per_download, connections),
                SettingField::ConnectionsPerDownload,
                d.connections_per_download,
            ),
            speed_limit: fix.pick(
                read(raw.speed_limit_bytes_per_second, speed_limit),
                SettingField::SpeedLimit,
                d.speed_limit,
            ),
            main_folder: fix.pick(main_folder, SettingField::MainFolder, d.main_folder),
            sorting: raw.sort_by_category.map_or(d.sorting, sorting),
            media_quality: raw.media_quality.unwrap_or(d.media_quality),
            media_compatibility: raw.media_compatibility.unwrap_or(d.media_compatibility),
            media_subtitles: raw.media_subtitles.unwrap_or(d.media_subtitles),
            playlist_subfolder: raw.playlist_subfolder.unwrap_or(d.playlist_subfolder),
            cookies_from_browser: raw.cookies.map_or(
                d.cookies_from_browser,
                |cookies| match cookies {
                    Cookies::None => None,
                    Cookies::From(browser) => Some(browser),
                },
            ),
            monitor_clipboard: raw.monitor_clipboard.unwrap_or(d.monitor_clipboard),
            start_with_system: raw.start_with_system.unwrap_or(d.start_with_system),
            record_origin_url: raw.record_origin_url.unwrap_or(d.record_origin_url),
            check_updates: raw.check_updates.unwrap_or(d.check_updates),
            test_versions: raw.test_versions.unwrap_or(d.test_versions),
            auto_retry: raw.auto_retry.unwrap_or(d.auto_retry),
            retry: fix.pick(
                read(raw.max_retries, retry_policy),
                SettingField::MaxRetries,
                d.retry,
            ),
            start_before_confirmation: raw
                .start_before_confirmation
                .unwrap_or(d.start_before_confirmation),
            show_progress_window: raw.show_progress_window.unwrap_or(d.show_progress_window),
            show_completed_window: raw.show_completed_window.unwrap_or(d.show_completed_window),
            show_failure_window: raw.show_failure_window.unwrap_or(d.show_failure_window),
            theme: raw.theme.unwrap_or(d.theme),
        };
        Normalized {
            settings,
            corrected: fix.0,
        }
    }

    /// Validation stricte d'un changement demandé par l'interface : tous les champs sont attendus et
    /// valides, sinon la liste des champs refusés. L'existence du dossier n'est pas vérifiée ici (le
    /// moteur le crée au besoin).
    pub fn validate(raw: &RawSettings) -> Result<Self, Vec<SettingField>> {
        let refused = refused_fields(raw);
        let main_folder = raw.main_folder.as_deref().map(SaveDir::new);
        match main_folder {
            Some(Ok(main_folder)) if refused.is_empty() => {
                // Tous les champs sont présents et valides : la lecture tolérante les garde tels quels.
                let anywhere = |_: &Path| true;
                let machine = Machine {
                    user_downloads: &main_folder,
                    folder_exists: &anywhere,
                };
                Ok(Self::normalize(raw, &machine).settings)
            }
            _ => Err(refused),
        }
    }
}

/// Champs absents ou invalides d'une demande de l'interface, dans l'ordre du contrat.
fn refused_fields(raw: &RawSettings) -> Vec<SettingField> {
    use SettingField as F;
    let checks = [
        (
            F::ConcurrentDownloads,
            raw.concurrent_downloads
                .and_then(concurrent_downloads)
                .is_some(),
        ),
        (
            F::ConnectionsPerDownload,
            raw.connections_per_download.and_then(connections).is_some(),
        ),
        (
            F::SpeedLimit,
            raw.speed_limit_bytes_per_second
                .and_then(speed_limit)
                .is_some(),
        ),
        (
            F::MainFolder,
            raw.main_folder
                .as_deref()
                .is_some_and(|f| SaveDir::new(f).is_ok()),
        ),
        (F::SortByCategory, raw.sort_by_category.is_some()),
        (F::MediaQuality, raw.media_quality.is_some()),
        (F::MediaCompatibility, raw.media_compatibility.is_some()),
        (F::MediaSubtitles, raw.media_subtitles.is_some()),
        (F::PlaylistSubfolder, raw.playlist_subfolder.is_some()),
        (F::CookiesFromBrowser, raw.cookies.is_some()),
        (F::MonitorClipboard, raw.monitor_clipboard.is_some()),
        (F::StartWithSystem, raw.start_with_system.is_some()),
        (F::RecordOriginUrl, raw.record_origin_url.is_some()),
        (F::CheckUpdates, raw.check_updates.is_some()),
        (F::TestVersions, raw.test_versions.is_some()),
        (F::AutoRetry, raw.auto_retry.is_some()),
        (
            F::MaxRetries,
            raw.max_retries.and_then(retry_policy).is_some(),
        ),
        (
            F::StartBeforeConfirmation,
            raw.start_before_confirmation.is_some(),
        ),
        (F::ShowProgressWindow, raw.show_progress_window.is_some()),
        (F::ShowCompletedWindow, raw.show_completed_window.is_some()),
        (F::ShowFailureWindow, raw.show_failure_window.is_some()),
        (F::Theme, raw.theme.is_some()),
    ];
    checks
        .into_iter()
        .filter(|(_, valid)| !valid)
        .map(|(field, _)| field)
        .collect()
}

/// Un champ lu : absent, présent mais invalide, ou valide.
enum Read<T> {
    Absent,
    Invalid,
    Valid(T),
}

/// Lit un champ facultatif avec sa règle de validation.
fn read<R, T>(value: Option<R>, parse: impl FnOnce(R) -> Option<T>) -> Read<T> {
    match value.map(parse) {
        None => Read::Absent,
        Some(None) => Read::Invalid,
        Some(Some(valid)) => Read::Valid(valid),
    }
}

/// Champs remplacés par leur valeur par défaut, dans l'ordre.
#[derive(Debug, Default)]
struct Corrections(Vec<SettingField>);

impl Corrections {
    /// Valeur lue, ou la valeur par défaut ; un champ invalide est signalé.
    fn pick<T>(&mut self, value: Read<T>, field: SettingField, default: T) -> T {
        match value {
            Read::Valid(valid) => valid,
            Read::Invalid => {
                self.0.push(field);
                default
            }
            Read::Absent => default,
        }
    }
}

/// `Téléchargements/Tresse`, ou les Téléchargements eux-mêmes si ce chemin était trop long.
fn default_main_folder(user_downloads: &SaveDir) -> SaveDir {
    FileName::new(Settings::MAIN_FOLDER_NAME)
        .and_then(|name| user_downloads.child(&name))
        .unwrap_or_else(|_: CoreError| user_downloads.clone())
}

/// Utilisable ici : le dossier existe, ou au moins son parent (comme IDM-REA).
fn is_usable(dir: &SaveDir, exists: &dyn Fn(&Path) -> bool) -> bool {
    let path = dir.as_path();
    exists(path) || path.parent().is_some_and(exists)
}

fn concurrent_downloads(value: i64) -> Option<ConcurrentDownloads> {
    u8::try_from(value).ok().and_then(ConcurrentDownloads::new)
}

fn connections(value: i64) -> Option<ConnectionCount> {
    u8::try_from(value)
        .ok()
        .and_then(|count| ConnectionCount::new(count).ok())
}

fn speed_limit(value: i64) -> Option<SpeedLimit> {
    u64::try_from(value)
        .ok()
        .map(SpeedLimit::from_bytes_per_second)
}

fn retry_policy(value: i64) -> Option<RetryPolicy> {
    u32::try_from(value)
        .ok()
        .and_then(|max| RetryPolicy::new(max).ok())
}

const fn sorting(by_category: bool) -> Sorting {
    if by_category {
        Sorting::ByCategory
    } else {
        Sorting::Off
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Machine, RawSettings, SettingField, Settings, Theme};
    use crate::{CookieBrowser, MediaQuality, RetryPolicy, SaveDir, Sorting, SpeedLimit};

    fn downloads() -> SaveDir {
        SaveDir::new(std::env::temp_dir().join("Telechargements")).unwrap()
    }

    fn with_existing<T>(existing: &[PathBuf], run: impl FnOnce(&Machine<'_>) -> T) -> T {
        let user_downloads = downloads();
        let exists = |path: &Path| existing.iter().any(|known| known == path);
        run(&Machine {
            user_downloads: &user_downloads,
            folder_exists: &exists,
        })
    }

    fn complete() -> RawSettings {
        RawSettings {
            concurrent_downloads: Some(3),
            connections_per_download: Some(8),
            speed_limit_bytes_per_second: Some(0),
            main_folder: Some(downloads().as_path().join("Tresse").display().to_string()),
            sort_by_category: Some(true),
            media_quality: Some(MediaQuality::Best),
            media_compatibility: Some(crate::Compatibility::Compatible),
            media_subtitles: Some(crate::Subtitles::None),
            playlist_subfolder: Some(true),
            cookies: Some(super::Cookies::None),
            monitor_clipboard: Some(true),
            start_with_system: Some(false),
            record_origin_url: Some(false),
            check_updates: Some(true),
            test_versions: Some(false),
            auto_retry: Some(true),
            max_retries: Some(20),
            start_before_confirmation: Some(true),
            show_progress_window: Some(true),
            show_completed_window: Some(true),
            show_failure_window: Some(true),
            theme: Some(Theme::System),
        }
    }

    #[test]
    fn defaults_are_those_of_idm_rea_in_a_tresse_folder() {
        let settings = Settings::defaults(&downloads());
        assert_eq!(settings.concurrent_downloads.get(), 3);
        assert_eq!(settings.connections_per_download.get(), 8);
        assert_eq!(settings.speed_limit, SpeedLimit::Unlimited);
        assert_eq!(
            settings.main_folder.as_path(),
            downloads().as_path().join("Tresse")
        );
        assert_eq!(settings.sorting, Sorting::ByCategory);
        assert_eq!(settings.retry.max_attempts_without_progress(), 20);
        assert!(
            settings.monitor_clipboard && settings.auto_retry && settings.start_before_confirmation
        );
        assert_eq!(settings.cookies_from_browser, None);
        assert!(
            !settings.start_with_system,
            "démarrage avec le système : non par défaut"
        );
        assert!(
            !settings.record_origin_url,
            "adresse d'origine : non par défaut"
        );
        assert!(
            settings.check_updates,
            "nouvelles versions : cherchées par défaut"
        );
        assert!(!settings.test_versions, "versions de test : non par défaut");
    }

    #[test]
    fn set_01_un_dossier_d_un_autre_pc_est_remplace_par_les_telechargements_de_l_utilisateur() {
        let elsewhere = std::env::temp_dir()
            .join("autre-pc")
            .join("Downloads")
            .join("REAIDM");
        let raw = RawSettings {
            main_folder: Some(elsewhere.display().to_string()),
            ..RawSettings::default()
        };
        let normalized = with_existing(&[], |machine| Settings::normalize(&raw, machine));
        assert_eq!(
            normalized.settings.main_folder.as_path(),
            downloads().as_path().join("Tresse")
        );
        assert_eq!(normalized.corrected, [SettingField::MainFolder]);

        // Le dossier n'existe pas encore mais son parent oui : il est gardé (créé plus tard).
        let parent = elsewhere.parent().unwrap().to_path_buf();
        let kept = with_existing(&[parent], |machine| Settings::normalize(&raw, machine));
        assert_eq!(kept.settings.main_folder.as_path(), elsewhere);
        assert_eq!(kept.corrected, Vec::<SettingField>::new());
    }

    #[test]
    fn out_of_range_values_fall_back_to_their_defaults_and_are_reported() {
        let raw = RawSettings {
            concurrent_downloads: Some(50),
            connections_per_download: Some(0),
            speed_limit_bytes_per_second: Some(-1),
            max_retries: Some(1000),
            main_folder: Some("relatif".to_owned()),
            ..RawSettings::default()
        };
        let normalized = with_existing(&[], |machine| Settings::normalize(&raw, machine));
        let defaults = Settings::defaults(&downloads());
        assert_eq!(normalized.settings, defaults);
        assert_eq!(
            normalized.corrected,
            [
                SettingField::ConcurrentDownloads,
                SettingField::ConnectionsPerDownload,
                SettingField::SpeedLimit,
                SettingField::MainFolder,
                SettingField::MaxRetries,
            ]
        );
    }

    #[test]
    fn missing_fields_take_their_defaults_silently() {
        let normalized = with_existing(&[], |machine| {
            Settings::normalize(&RawSettings::default(), machine)
        });
        assert_eq!(normalized.settings, Settings::defaults(&downloads()));
        assert_eq!(normalized.corrected, Vec::<SettingField>::new());
    }

    #[test]
    fn valid_values_are_kept() {
        let raw = RawSettings {
            concurrent_downloads: Some(10),
            connections_per_download: Some(16),
            speed_limit_bytes_per_second: Some(512 * 1024),
            sort_by_category: Some(false),
            cookies: Some(super::Cookies::From(CookieBrowser::Firefox)),
            max_retries: Some(5),
            theme: Some(Theme::Dark),
            ..RawSettings::default()
        };
        let settings = with_existing(&[], |machine| Settings::normalize(&raw, machine)).settings;
        assert_eq!(settings.concurrent_downloads.get(), 10);
        assert_eq!(settings.connections_per_download.get(), 16);
        assert_eq!(
            settings.speed_limit,
            SpeedLimit::from_bytes_per_second(512 * 1024)
        );
        assert_eq!(settings.sorting, Sorting::Off);
        assert_eq!(settings.cookies_from_browser, Some(CookieBrowser::Firefox));
        assert_eq!(settings.retry, RetryPolicy::new(5).unwrap());
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn validation_accepts_a_complete_request_and_names_every_refused_field() {
        assert!(Settings::validate(&complete()).is_ok());
        let mut raw = complete();
        raw.concurrent_downloads = Some(0);
        raw.main_folder = Some("relatif".to_owned());
        raw.theme = None;
        assert_eq!(
            Settings::validate(&raw),
            Err(vec![
                SettingField::ConcurrentDownloads,
                SettingField::MainFolder,
                SettingField::Theme,
            ])
        );
    }

    #[test]
    fn one_refused_field_is_enough_to_refuse_the_request() {
        let mut raw = complete();
        raw.theme = None;
        assert_eq!(Settings::validate(&raw), Err(vec![SettingField::Theme]));
        let folder = downloads();
        let anywhere = |_: &Path| true;
        let machine = Machine {
            user_downloads: &folder,
            folder_exists: &anywhere,
        };
        let shown = format!("{machine:?}");
        assert!(
            shown.starts_with("Machine") && shown.contains("user_downloads"),
            "{shown}"
        );
    }

    #[test]
    fn every_field_has_its_contract_name() {
        assert_eq!(
            SettingField::ConcurrentDownloads.contract_name(),
            "maxConcurrentDownloads"
        );
        assert_eq!(
            SettingField::MainFolder.contract_name(),
            "defaultSaveDirectory"
        );
        assert_eq!(
            SettingField::ShowFailureWindow.contract_name(),
            "showFailureWindow"
        );
    }
}
