//! Ce que la base garde d'un téléchargement, en types du domaine.

use std::path::PathBuf;

use tresse_core::{
    ByteCount, Category, DownloadId, DownloadKind, DownloadState, Failure, FileName, HttpUrl,
    RangeSupport, SaveDir, SegmentPlan,
};

/// Validateur HTTP du fichier distant, envoyé dans `If-Range` à chaque reprise (NEW-03).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    /// En-tête `ETag` (fort seulement).
    pub etag: Option<String>,
    /// En-tête `Last-Modified`.
    pub last_modified: Option<String>,
}

impl Validators {
    /// Longueur maximale gardée pour chaque validateur.
    pub const MAX_LEN: usize = 512;
}

/// Un téléchargement tel qu'enregistré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDownload {
    /// Identifiant.
    pub id: DownloadId,
    /// Adresse du fichier (ou de la page vidéo).
    pub url: HttpUrl,
    /// Page d'où vient le lien (en-tête `Referer`).
    pub page_url: Option<HttpUrl>,
    /// Nom du fichier, s'il est connu.
    pub file_name: Option<FileName>,
    /// Dossier, décidé à la création puis gardé (REL-19).
    pub save_dir: SaveDir,
    /// Catégorie.
    pub category: Category,
    /// Fichier direct ou vidéo.
    pub kind: DownloadKind,
    /// État.
    pub state: DownloadState,
    /// Dernier échec, s'il y en a un.
    pub failure: Option<Failure>,
    /// Plan de segments, si la taille est connue (et lisible).
    pub plan: Option<SegmentPlan>,
    /// Octets reçus sans plan (taille inconnue).
    pub downloaded_without_plan: ByteCount,
    /// Taille annoncée par le serveur (ou estimée par yt-dlp), gardée même sans plan : serveur sans
    /// plages, ou capture coupée avant la première progression enregistrée.
    pub announced_size: Option<ByteCount>,
    /// Le serveur accepte-t-il les plages ?
    pub ranges: RangeSupport,
    /// Validateurs du fichier distant.
    pub validators: Validators,
    /// Échecs consécutifs sans progrès.
    pub attempts: u32,
    /// Création, en millisecondes Unix.
    pub created_at: u64,
    /// Fin, en millisecondes Unix.
    pub completed_at: Option<u64>,
    /// Fichier partiel, s'il n'est pas à l'emplacement habituel (`<dossier>/<nom>.part`, import
    /// d'IDM-REA).
    pub partial_file: Option<PathBuf>,
    /// Dossier principal d'un téléchargement pas encore rangé (nom inconnu) : il y sera rangé
    /// quand le nom sera connu, même si les réglages ont changé entre-temps (REL-19).
    pub sort_root: Option<SaveDir>,
}

impl StoredDownload {
    /// Octets reçus.
    pub fn downloaded(&self) -> ByteCount {
        self.plan
            .as_ref()
            .map_or(self.downloaded_without_plan, SegmentPlan::downloaded)
    }
}

/// Progression d'un téléchargement actif, enregistrée en lot au plus une fois par seconde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// Téléchargement.
    pub id: DownloadId,
    /// État.
    pub state: DownloadState,
    /// Plan à jour (taille et segments) ; aucun si la taille est inconnue. Suffit à reprendre :
    /// la taille est enregistrée avec les segments.
    pub plan: Option<SegmentPlan>,
    /// Octets reçus sans plan.
    pub downloaded_without_plan: ByteCount,
    /// Taille annoncée, enregistrée sans plan (`StoredDownload::announced_size`).
    pub announced_size: Option<ByteCount>,
    /// Échecs consécutifs sans progrès.
    pub attempts: u32,
}

/// Ligne ignorée ou réparée à la lecture (NEW-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anomaly {
    /// Identifiant tel qu'enregistré (coupé à 64 caractères).
    pub id: String,
    /// Raison, pour le journal.
    pub reason: &'static str,
}
