//! Réglages, informations sur l'application et état des composants.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::media::{Compatibility, MediaQuality, Subtitles};

/// Thème de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    /// Suit le système.
    System,
    /// Sombre.
    Dark,
    /// Clair.
    Light,
}

/// Navigateur dont yt-dlp peut lire les cookies (vidéos qui exigent une connexion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CookieBrowser {
    /// Firefox
    Firefox,
    /// Chrome
    Chrome,
    /// Edge
    Edge,
    /// Brave
    Brave,
    /// Opera
    Opera,
    /// Vivaldi
    Vivaldi,
}

/// Réglages de Tresse (valeurs par défaut reprises d'IDM-REA).
#[expect(
    clippy::struct_excessive_bools,
    reason = "réglages indépendants affichés comme des interrupteurs ; une énumération par réglage n'apporterait rien"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct Settings {
    /// Téléchargements simultanés (1 à 10).
    pub max_concurrent_downloads: u8,
    /// Connexions par téléchargement (1 à 16).
    pub connections_per_download: u8,
    /// Limite de vitesse globale ; absente = illimitée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_limit_bytes_per_second: Option<u64>,
    /// Dossier principal (Téléchargements/Tresse).
    pub default_save_directory: String,
    /// Range chaque fichier dans le sous-dossier de sa catégorie.
    pub sort_by_category: bool,
    /// Qualité vidéo proposée par défaut.
    pub media_quality: MediaQuality,
    /// Format vidéo proposé par défaut.
    pub media_compatibility: Compatibility,
    /// Sous-titres proposés par défaut.
    pub media_subtitles: Subtitles,
    /// Range les vidéos d'une playlist dans un sous-dossier.
    pub playlist_subfolder: bool,
    /// Navigateur dont on lit les cookies pour les vidéos ; absent = aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookies_from_browser: Option<CookieBrowser>,
    /// Propose de télécharger les liens copiés.
    pub monitor_clipboard: bool,
    /// Relance les téléchargements interrompus par une erreur passagère.
    pub auto_retry: bool,
    /// Tentatives consécutives sans progrès avant d'abandonner (1 à 100).
    pub max_retries: u8,
    /// Commence le téléchargement dès l'ouverture de la fenêtre de capture.
    pub start_before_confirmation: bool,
    /// Ouvre la fenêtre de suivi pour un téléchargement lancé seul.
    pub show_progress_window: bool,
    /// Affiche la fenêtre "Téléchargement terminé".
    pub show_completed_window: bool,
    /// Affiche l'alerte d'échec.
    pub show_failure_window: bool,
    /// Démarre avec la session, dans la zone de notification (absent : non).
    #[serde(default)]
    pub start_with_system: bool,
    /// Note l'adresse d'origine des fichiers terminés, sans identifiants ni paramètres (Linux :
    /// attributs étendus `user.xdg.origin.url` ; sans effet sous Windows, où la marque Web est
    /// toujours posée) ; absent : non.
    #[serde(default)]
    pub record_origin_url: bool,
    /// Cherche une nouvelle version une fois par jour au plus (NEW-29, ajout compatible du
    /// 2026-12-15) ; absent : oui.
    #[serde(default = "yes")]
    pub check_updates: bool,
    /// Propose aussi les versions de test (`vX.Y.Z-beta.N`) ; absent : non.
    #[serde(default)]
    pub test_versions: bool,
    /// Thème de l'interface.
    pub theme: ThemePreference,
}

/// Système d'exploitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    /// Windows
    Windows,
    /// Linux
    Linux,
    /// macOS (non pris en charge en v1)
    Macos,
}

/// Backend réel ou simulation (affichée clairement par l'interface).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BackendMode {
    /// Téléchargements factices, sans réseau (développement de l'interface).
    Simulation,
    /// Moteur réel.
    Real,
}

/// Données d'IDM-REA reprises au premier démarrage (récapitulatif de la fenêtre principale).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    /// Téléchargements repris (les téléchargements en cours reviennent en pause).
    pub downloads: u32,
    /// Réglages repris.
    pub settings: bool,
    /// Noms corrigés pour être valides sous Windows et Linux.
    pub renamed: u32,
    /// Fichiers partiels introuvables : ces téléchargements repartiront du début.
    pub restarted: u32,
    /// Téléchargements dont les cookies n'ont pas été repris (jamais importés, par sécurité).
    pub cookies_dropped: u32,
    /// Torrents laissés de côté (hors v1).
    pub torrents_ignored: bool,
    /// Entrées illisibles, ignorées.
    pub skipped: u32,
}

/// Informations générales (`getInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Version du contrat ([`crate::API_VERSION`]).
    pub api_version: u32,
    /// Version de l'application.
    pub app_version: String,
    /// Système.
    pub platform: Platform,
    /// Réel ou simulation.
    pub mode: BackendMode,
    /// Données d'IDM-REA reprises à ce démarrage (le premier) ; absent sinon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub import: Option<ImportSummary>,
}

/// État d'un composant vidéo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ToolState {
    /// Absent.
    Missing,
    /// Installation en cours.
    Installing,
    /// Installé et vérifié.
    Installed,
}

/// Un composant vidéo (yt-dlp, Deno, ffmpeg).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ToolStatus {
    /// Nom affiché.
    pub name: String,
    /// État.
    pub state: ToolState,
    /// Version installée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// État des composants vidéo (`getToolsStatus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
    /// Composants, dans l'ordre d'installation.
    pub components: Vec<ToolStatus>,
}

/// Famille de navigateur : elle fixe la façon de charger l'extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BrowserFamily {
    /// Chrome, Chromium, Brave, Edge, Vivaldi : dossier chargé en mode développeur.
    Chromium,
    /// Firefox : module temporaire (une extension non signée par Mozilla ne s'installe pas).
    Firefox,
    /// `LibreWolf` : fichier `.xpi`, une fois les extensions non signées permises.
    LibreWolf,
}

/// Navigateur installé sur ce poste (`listBrowsers`, Réglages > Navigateur).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstalledBrowser {
    /// Identifiant stable (`chrome`, `chromium`, `brave`, `edge`, `vivaldi`, `firefox`,
    /// `librewolf`).
    pub id: String,
    /// Nom affiché.
    pub name: String,
    /// Famille.
    pub family: BrowserFamily,
    /// Page de ses extensions (`brave://extensions`, `about:addons`...).
    pub extensions_page: String,
    /// L'hôte de Tresse est déclaré à ce navigateur.
    pub host_declared: bool,
}

/// `setupExtension` : aide à l'ajout de l'extension dans un navigateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionSetupRequest {
    /// Identifiant du navigateur (`InstalledBrowser::id`).
    pub browser: String,
}

/// Ce que `setupExtension` a ouvert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ExtensionSetup {
    /// Page d'extensions du navigateur (`chrome://extensions`, `about:addons`...).
    pub extensions_page: String,
    /// La page a été ouverte par Tresse ; sinon (famille Chromium, qui refuse ces adresses en
    /// ligne de commande), le navigateur est seulement lancé et l'adresse est à coller.
    pub page_opened: bool,
    /// Dossier ou fichier de l'extension à choisir dans cette page (montré dans le gestionnaire
    /// de fichiers) ; absent si l'extension n'est pas installée avec l'application.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Liaison avec l'extension du navigateur (`getBrowserStatus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct BrowserStatus {
    /// Hôte de messagerie native déclaré aux navigateurs.
    pub host_registered: bool,
    /// Dernier message reçu de l'extension (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_contact: Option<String>,
}

/// Valeur par défaut d'un réglage activé.
const fn yes() -> bool {
    true
}
