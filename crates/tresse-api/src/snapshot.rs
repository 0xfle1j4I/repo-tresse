//! État d'un téléchargement vu par l'interface, progression et erreurs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Identifiant d'un téléchargement (UUID en chaîne).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct DownloadId(pub String);

/// Étape d'un téléchargement (machine à états : `docs/03-methodologie.md`, 3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    /// Commencé pendant que la fenêtre de capture attend la décision de l'utilisateur.
    PendingConfirmation,
    /// En attente d'une place libre.
    Queued,
    /// Interrogation du serveur.
    Connecting,
    /// Transfert en cours.
    Downloading,
    /// Nouvelle tentative planifiée (`retryAt`).
    Retrying,
    /// Arrêté par l'utilisateur ; reprise possible.
    Paused,
    /// Échec définitif (`failure`).
    Failed,
    /// Terminé, fichier à sa place.
    Completed,
}

/// Catégorie de rangement (sous-dossier de Téléchargements/Tresse).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    /// Vidéos
    Videos,
    /// Musique
    Music,
    /// Documents
    Documents,
    /// Archives
    Archives,
    /// Programmes
    Programs,
    /// Images
    Images,
    /// Autres
    Other,
}

/// Nature du téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DownloadKind {
    /// Fichier direct (moteur HTTP multi-connexions).
    File,
    /// Vidéo ou musique extraite par yt-dlp.
    Media,
}

/// Une plage d'octets du fichier et la connexion qui la télécharge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SegmentSnapshot {
    /// Premier octet.
    pub start: u64,
    /// Dernier octet (inclus).
    pub end: u64,
    /// Octets reçus depuis `start`.
    pub downloaded: u64,
    /// Numéro de la connexion (1, 2, 3...) : choisit la couleur du brin dans la barre de segments.
    pub connection: u16,
}

/// Nature d'un échec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    /// Connexion impossible ou coupée.
    Connection,
    /// Le serveur ne répond plus.
    Timeout,
    /// Erreur du serveur (5xx).
    Server,
    /// Serveur saturé (429, 503).
    Busy,
    /// Accès refusé ou lien expiré.
    Forbidden,
    /// Fichier introuvable (404).
    NotFound,
    /// Disque plein ou écriture impossible.
    Disk,
    /// Contenu inattendu (page web au lieu du fichier...).
    Content,
}

/// Échec expliqué à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct Failure {
    /// Nature de l'échec.
    pub kind: FailureKind,
    /// Message en français, prêt à afficher.
    pub message: String,
    /// Message du serveur, à afficher en texte brut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_detail: Option<String>,
    /// Tentatives faites.
    pub attempts: u32,
    /// Octets conservés pour une reprise.
    pub kept_bytes: u64,
}

/// Instantané complet d'un téléchargement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct DownloadSnapshot {
    /// Identifiant.
    pub id: DownloadId,
    /// Nom affiché : fichier, sinon titre de la vidéo, sinon nom tiré de l'adresse.
    pub display_name: String,
    /// Hôte d'origine seulement (jamais l'URL complète, qui peut contenir des jetons).
    pub source_host: String,
    /// Adresse en `http:` (donnée, ou atteinte après redirections) : connexion non chiffrée, le
    /// fichier peut être modifié en route (modèle de menaces, T17).
    #[serde(default)]
    pub unencrypted: bool,
    /// Adresse de cette machine ou du réseau local : `localhost`, `192.168.x.x`... (T31).
    #[serde(default)]
    pub local_network: bool,
    /// Fichier direct ou vidéo.
    pub kind: DownloadKind,
    /// Catégorie de rangement.
    pub category: Category,
    /// Étape.
    pub status: DownloadStatus,
    /// Étape en clair ("Fusion de la vidéo et de l'audio...").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_detail: Option<String>,
    /// Dossier de destination.
    pub save_dir: String,
    /// Nom du fichier, quand il est connu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Taille totale, si le serveur l'annonce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    /// Octets reçus et écrits.
    pub downloaded_bytes: u64,
    /// Vitesse pendant le transfert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_bytes_per_second: Option<u64>,
    /// Temps restant estimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    /// Le serveur accepte la reprise (donnée, pas un choix de comportement).
    pub resumable: bool,
    /// Segments (fichiers directs seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<SegmentSnapshot>>,
    /// Heure de la prochaine tentative (RFC 3339, statut `retrying`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<String>,
    /// Échec, si le statut est `failed` (ou dernière erreur pendant `retrying`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// Ajout (RFC 3339, UTC).
    pub created_at: String,
    /// Fin (RFC 3339, UTC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
}

/// Progression d'un téléchargement actif (événement `progress`, 10 par seconde au plus).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ProgressTick {
    /// Téléchargement concerné.
    pub id: DownloadId,
    /// Octets reçus.
    pub downloaded_bytes: u64,
    /// Vitesse instantanée lissée.
    pub speed_bytes_per_second: u64,
    /// Temps restant estimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    /// Segments à jour (fichiers directs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<SegmentSnapshot>>,
}

/// Code d'erreur d'une requête.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// Paramètre invalide (`fields` dit lesquels).
    InvalidInput,
    /// Téléchargement inconnu.
    NotFound,
    /// Action impossible dans l'état actuel (reprendre un téléchargement terminé...).
    InvalidTransition,
    /// Disque plein.
    DiskFull,
    /// Outils vidéo absents.
    ToolsMissing,
    /// Backend occupé, réessayer.
    Busy,
    /// Fonction indisponible dans ce mode (simulation).
    Unavailable,
    /// Action sensible : l'utilisateur doit la confirmer (ouvrir un exécutable).
    ConfirmationRequired,
    /// Erreur interne (détail dans les journaux seulement).
    Internal,
}

/// Erreur renvoyée à l'interface : jamais de détail interne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ApiError {
    /// Code stable, pour le traitement par l'interface.
    pub code: ErrorCode,
    /// Message en français, prêt à afficher.
    pub message: String,
    /// Champs en cause (`invalidInput`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<String>>,
}

impl ApiError {
    /// Erreur de saisie sur un champ.
    pub fn invalid(field: &str, message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::InvalidInput,
            message: message.into(),
            fields: Some(vec![field.to_owned()]),
        }
    }

    /// Téléchargement inconnu.
    pub fn not_found() -> Self {
        Self {
            code: ErrorCode::NotFound,
            message: "Ce téléchargement n'existe plus.".to_owned(),
            fields: None,
        }
    }

    /// Erreur sans champ.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fields: None,
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}
