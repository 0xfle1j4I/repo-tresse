//! Vidéos et musique : yt-dlp, Deno et ffmpeg (ADR-0007).
//!
//! Rôle (phase 5) : installation des outils depuis des versions épinglées et vérifiées
//! (`tools.toml`), lancement sans shell, arguments sûrs (`--ignore-config`, `--` avant l'adresse,
//! jamais `--exec` ni `-U`), lecture de la progression, analyse des qualités et des playlists,
//! erreurs traduites et classées.
//!
//! Fait :
//! - T5.3 [`arguments`] : lignes de commande (MED-05 à MED-09) ;
//! - T5.4 [`progress`] : lignes balisées de yt-dlp (MED-01 à MED-04, fuzz `ytdlp_progress`) ;
//! - T5.5 [`info`] : réponse de `-J --flat-playlist` (MED-13 à MED-15) ;
//! - T5.6 [`errors`] (MED-16, MED-17, ERR-05) et [`leftovers`] (MED-20) ;
//! - [`checksums`] : fichiers d'empreintes (MED-10 à MED-12).
//!
//! Couches : dépend de `tresse-core` (et de `tresse-engine` pour télécharger les outils) ; jamais
//! de base de données ni d'interface (`cargo xtask check-layers`).

pub mod arguments;
pub mod checksums;
pub mod errors;
pub mod info;
pub mod install;
pub mod leftovers;
mod messages;
pub mod process;
pub mod progress;
mod text;
pub mod tools;
pub mod ytdlp;

/// Erreurs de `tresse-media`.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MediaError {
    /// yt-dlp ne sait pas écrire dans ce dossier : `$` dans le chemin (yt-dlp y remplacerait des
    /// variables d'environnement) ou chemin non UTF-8.
    #[error("dossier de destination inutilisable par yt-dlp")]
    UnsupportedDirectory,
    /// Réponse de yt-dlp illisible (pas un objet JSON).
    #[error("réponse de yt-dlp illisible")]
    UnreadableOutput,
    /// Réponse de yt-dlp au-delà de la taille admise.
    #[error("réponse de yt-dlp trop volumineuse")]
    OutputTooLarge,
}
