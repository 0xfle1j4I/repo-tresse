//! Requêtes de l'interface et leurs réponses simples. Les champs inconnus sont refusés.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::media::{AnalysisScope, MediaOptions};
use crate::settings::Settings;
use crate::snapshot::{Category, DownloadId, DownloadSnapshot};

/// Filtre d'état du panneau latéral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StatusFilter {
    /// Tous.
    All,
    /// En cours (en file, connexion, transfert, nouvelle tentative).
    Active,
    /// Terminés.
    Completed,
    /// Inachevés (en pause, échoués).
    Unfinished,
}

/// Filtre d'une liste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct ListFilter {
    /// Filtre d'état.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusFilter>,
    /// Catégorie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    /// Texte cherché dans le nom (insensible à la casse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
}

/// `listDownloads`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct ListRequest {
    /// Filtre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<ListFilter>,
    /// Décalage (pagination).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// Taille de page (500 au plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Page de résultats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListPage {
    /// Éléments de la page, du plus récent au plus ancien.
    pub items: Vec<DownloadSnapshot>,
    /// Nombre total d'éléments correspondant au filtre.
    pub total: u32,
}

/// Démarrer tout de suite ou ajouter en pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StartMode {
    /// Démarre dès qu'une place est libre.
    Now,
    /// Ajoute en pause.
    Paused,
}

/// `addDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct AddRequest {
    /// Adresse http ou https.
    pub url: String,
    /// Dossier choisi à la main ; sinon rangement automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<String>,
    /// Nom choisi ; sinon celui donné par le serveur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Démarrage.
    pub start_mode: StartMode,
}

/// `addMediaDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct AddMediaRequest {
    /// Adresse de la page vidéo.
    pub url: String,
    /// Dossier choisi à la main ; sinon Vidéos ou Musique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<String>,
    /// Qualité, format, sous-titres, titre.
    pub options: MediaOptions,
    /// Démarrage.
    pub start_mode: StartMode,
}

/// `analyzeMedia`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalyzeRequest {
    /// Adresse de la page.
    pub url: String,
    /// Vidéo seule ou playlist.
    pub scope: AnalysisScope,
}

/// Nature d'une adresse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    /// Fichier à télécharger tel quel.
    File,
    /// Page dont il faut extraire la vidéo.
    Media,
}

/// `classifyLink`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassifyRequest {
    /// Adresse.
    pub url: String,
}

/// Réponse de `classifyLink`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ClassifyResult {
    /// Fichier ou vidéo.
    pub kind: LinkKind,
    /// Catégorie de rangement (vidéos pour une page vidéo, sinon d'après l'extension).
    pub category: Category,
    /// Nom tiré de l'adresse, décodé et nettoyé (caractères de direction retirés) ; absent si
    /// l'adresse finit par `/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

/// Requête qui ne porte qu'un identifiant (démarrer, mettre en pause, annuler...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdRequest {
    /// Téléchargement visé.
    pub id: DownloadId,
}

/// Que faire du fichier en retirant un téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RemoveFiles {
    /// Garder le fichier terminé (le fichier partiel est toujours supprimé).
    Keep,
    /// Supprimer aussi le fichier terminé.
    DeleteCompleted,
}

/// `removeDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoveRequest {
    /// Téléchargement visé.
    pub id: DownloadId,
    /// Sort du fichier.
    pub files: RemoveFiles,
}

/// `confirmDownload` (fenêtre de capture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct ConfirmRequest {
    /// Téléchargement en attente de confirmation.
    pub id: DownloadId,
    /// Autre dossier choisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<String>,
    /// Autre nom choisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

/// `moveDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct MoveRequest {
    /// Téléchargement visé.
    pub id: DownloadId,
    /// Nouveau dossier.
    pub save_dir: String,
    /// Nouveau nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

/// `openFolder` : dossier d'un téléchargement, d'une catégorie, ou dossier principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct OpenFolderRequest {
    /// Téléchargement dont on ouvre le dossier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<DownloadId>,
    /// Catégorie dont on ouvre le sous-dossier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
}

/// Nombre d'éléments touchés par une action groupée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Affected {
    /// Nombre d'éléments.
    pub affected: u32,
}

/// `setSchedule` : départ programmé de la file (ajout compatible du 2026-12-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct ScheduleRequest {
    /// Heure de départ (RFC 3339, à venir, une semaine au plus) ; absente = annuler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// Réponse de `getSchedule` et de `setSchedule`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct Schedule {
    /// Heure de départ programmée (RFC 3339, UTC) ; absente = aucune.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// `checkUpdate` : nouvelle version publiée (NEW-29, ajout compatible du 2026-12-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct CheckUpdateRequest {
    /// Interroge les versions publiées maintenant ; sinon, renvoie le dernier résultat connu.
    #[serde(default)]
    pub now: bool,
}

/// Réponse de `checkUpdate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct UpdateStatus {
    /// Version de cette application.
    pub current: String,
    /// Dernière interrogation réussie (RFC 3339, UTC) ; absente = jamais.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
    /// Version plus récente que `current` ; absente = à jour (ou jamais vérifié).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available: Option<AvailableUpdate>,
}

/// Version publiée plus récente que l'application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    /// Numéro (`X.Y.Z` ou `X.Y.Z-beta.N`).
    pub version: String,
    /// Version de test (pre-release).
    pub test: bool,
}

/// Adresses demandées au plus par `findByAddress` (autant que la fenêtre Ajouter en accepte).
pub const MAX_FIND_ADDRESSES: usize = 200;

/// `findByAddress` : téléchargements déjà présents pour ces adresses (fenêtre Ajouter), pour reprendre
/// au lieu d'ajouter un doublon (ajout compatible du 2026-12-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindByAddressRequest {
    /// Adresses saisies (`MAX_FIND_ADDRESSES` au plus) ; une adresse invalide est ignorée.
    pub urls: Vec<String>,
}

/// Un téléchargement déjà présent pour une adresse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FoundDownload {
    /// Adresse, telle que demandée (`findByAddress`) ou celle du téléchargement (`findSameAddress`).
    pub url: String,
    /// Le plus récent des téléchargements de cette adresse (captures en attente exclues).
    pub download: DownloadSnapshot,
}

/// Réponse de `findByAddress` et de `findSameAddress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FoundDownloads {
    /// Au plus un par adresse, dans l'ordre de la demande.
    pub found: Vec<FoundDownload>,
}

/// `listMissingFiles` : téléchargements terminés dont le fichier n'est plus sur le disque (supprimé
/// ou déplacé hors de Tresse), pour les retirer de la liste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MissingFiles {
    /// Téléchargements concernés.
    pub ids: Vec<DownloadId>,
}

/// `updateSettings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSettingsRequest {
    /// Réglages complets.
    pub settings: Settings,
}

/// Requête simulée du navigateur (mode simulation seulement), pour tester les fenêtres de capture,
/// vidéo et liens sans l'extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SimulatedRequest {
    /// Un fichier confié par le navigateur (fenêtre de capture).
    Capture,
    /// Une vidéo d'une page (fenêtre vidéo).
    Media,
    /// Les liens d'une page (fenêtre des liens).
    Links,
}

/// `simulateBrowserRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulateRequest {
    /// Type de requête simulée.
    pub kind: SimulatedRequest,
}

/// Fenêtres de l'interface (`openWindow`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WindowKind {
    /// Ajouter des adresses.
    Ajouter,
    /// Suivi d'un téléchargement (`id` requis).
    Suivi,
    /// Téléchargement terminé (`id` requis).
    Termine,
    /// Alerte d'échec (`id` requis).
    Echec,
    /// Capture du navigateur (`id` requis).
    Capture,
    /// Réglages.
    Reglages,
    /// À propos.
    Apropos,
}

/// `openWindow`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct OpenWindowRequest {
    /// Fenêtre voulue.
    pub kind: WindowKind,
    /// Téléchargement concerné.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<DownloadId>,
    /// Adresse à préremplir (fenêtre Ajouter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Confirmation explicite de l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OpenConfirmation {
    /// L'utilisateur a confirmé l'ouverture d'un exécutable.
    ExecutableConfirmed,
}

/// `openFile` : un exécutable n'est ouvert qu'avec une confirmation (NEW-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(optional_fields)]
pub struct OpenFileRequest {
    /// Téléchargement terminé à ouvrir.
    pub id: DownloadId,
    /// Confirmation pour un exécutable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation: Option<OpenConfirmation>,
}
