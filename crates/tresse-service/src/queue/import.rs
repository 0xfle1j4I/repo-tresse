//! Reprise des données d'IDM-REA au premier démarrage (plan, section 11 ; T9.5) : une seule fois,
//! quand la base d'état vient d'être créée (jamais après la mise de côté d'une base abîmée) et que le
//! dossier d'IDM-REA (`%LOCALAPPDATA%\DownloadManager`) existe. Rien n'y est modifié ni supprimé ;
//! les cookies ne sont jamais repris.

use std::path::Path;

use tresse_api::ImportSummary;
use tresse_store::{IdmImport, OpenReport, import_idm_rea};

/// Données d'IDM-REA à reprendre, si c'est le premier démarrage et qu'elles existent. Une lecture
/// impossible est journalisée puis ignorée : Tresse démarre quand même.
pub(super) fn first_start(dir: Option<&Path>, opened: &OpenReport) -> Option<IdmImport> {
    let dir = dir.filter(|dir| dir.is_dir())?;
    if !opened.created || opened.set_aside.is_some() {
        return None;
    }
    match import_idm_rea(dir) {
        Ok(import) => Some(import),
        Err(error) => {
            tracing::warn!(erreur = %error, "données d'IDM-REA illisibles, non reprises");
            None
        }
    }
}

/// Récapitulatif montré à l'utilisateur.
pub(super) fn summary(import: &IdmImport) -> ImportSummary {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let report = &import.report;
    ImportSummary {
        downloads: count(import.downloads.len()),
        settings: import.settings.is_some(),
        renamed: count(report.renamed),
        restarted: count(report.partial_missing),
        cookies_dropped: count(report.cookies_dropped),
        torrents_ignored: report.torrents_ignored,
        skipped: count(report.skipped.len()),
    }
}
