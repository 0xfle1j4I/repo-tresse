//! Événements poussés du backend vers l'interface, et données des fenêtres secondaires.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::requests::LinkKind;
use crate::settings::Settings;
use crate::snapshot::{DownloadId, DownloadSnapshot, Failure, ProgressTick};

/// Origine d'une capture du navigateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct CaptureSource {
    /// Titre de la page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_title: Option<String>,
    /// Hôte de la page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_host: Option<String>,
}

/// Un lien envoyé par le navigateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct LinkItem {
    /// Adresse.
    pub url: String,
    /// Texte du lien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Événement du backend (union étiquetée par `type`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BackendEvent {
    /// Premier événement de chaque abonnement : la liste complète (hors captures en attente).
    Resync {
        /// Téléchargements de la liste.
        downloads: Vec<DownloadSnapshot>,
    },
    /// Ajout confirmé.
    DownloadAdded {
        /// Nouvel élément.
        download: DownloadSnapshot,
    },
    /// Changement d'état, de nom ou de dossier.
    DownloadChanged {
        /// État complet.
        download: DownloadSnapshot,
    },
    /// Retrait.
    DownloadRemoved {
        /// Élément retiré.
        id: DownloadId,
    },
    /// Progression des actifs (10 par seconde au plus).
    Progress {
        /// Un élément par téléchargement actif.
        items: Vec<ProgressTick>,
    },
    /// Téléchargement terminé (fenêtre "Terminé").
    DownloadFinished {
        /// Élément terminé.
        id: DownloadId,
    },
    /// Échec définitif (alerte d'échec).
    DownloadFailed {
        /// Élément en échec.
        id: DownloadId,
        /// Explication.
        failure: Failure,
    },
    /// Le navigateur a confié un fichier : fenêtre de capture (le transfert a peut-être commencé).
    CaptureRequested {
        /// Téléchargement en attente de confirmation.
        download: DownloadSnapshot,
        /// Page d'origine.
        source: CaptureSource,
    },
    /// Le navigateur demande la fenêtre vidéo.
    MediaRequested {
        /// Adresse de la page ou du flux.
        url: String,
        /// Titre de la page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        page_title: Option<String>,
        /// Nom proposé par l'extension.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        suggested_name: Option<String>,
    },
    /// Le navigateur envoie une liste de liens.
    LinksRequested {
        /// Liens.
        links: Vec<LinkItem>,
        /// Titre de la page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        page_title: Option<String>,
    },
    /// Seconde instance lancée : ramener la fenêtre principale.
    ActivateRequested,
    /// Lien copié dans le presse-papiers qui ressemble à un téléchargement (UI-07) : bandeau
    /// "Télécharger" dans la fenêtre principale.
    ClipboardLink {
        /// Adresse.
        url: String,
        /// Fichier ou page vidéo.
        kind: LinkKind,
        /// Nom tiré de l'adresse.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        file_name: Option<String>,
    },
    /// Installation des composants vidéo.
    ToolsProgress {
        /// Composant en cours.
        component: String,
        /// Rang (à partir de 1).
        index: u32,
        /// Nombre de composants.
        count: u32,
        /// Octets reçus.
        downloaded: u64,
        /// Taille totale.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        total: Option<u64>,
    },
    /// Réglages modifiés.
    SettingsChanged {
        /// Nouveaux réglages.
        settings: Settings,
    },
    /// Départ programmé de la file modifié, annulé ou passé (ajout compatible du 2026-12-14).
    ScheduleChanged {
        /// Heure de départ (RFC 3339, UTC) ; absente = aucune.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        at: Option<String>,
    },
    /// Vérification quotidienne : une version plus récente est publiée (NEW-29, ajout compatible
    /// du 2026-12-15). Annoncée une fois par version et par session.
    UpdateAvailable {
        /// La version.
        update: crate::AvailableUpdate,
    },
}

/// Données d'ouverture d'une fenêtre secondaire (lues une fois par la fenêtre).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WindowPayload {
    /// Fenêtre vidéo.
    Media {
        /// Adresse à analyser.
        url: String,
        /// Titre de la page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        page_title: Option<String>,
        /// Nom proposé.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        suggested_name: Option<String>,
    },
    /// Fenêtre Ajouter, préremplie (lien copié).
    Ajouter {
        /// Adresses à ajouter.
        urls: Vec<String>,
    },
    /// Fenêtre des liens.
    Links {
        /// Liens à choisir.
        links: Vec<LinkItem>,
        /// Titre de la page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        page_title: Option<String>,
    },
}
