//! Messages en français des échecs propres à Tresse pendant une analyse ou un téléchargement vidéo
//! (ceux de yt-dlp sont traduits par [`crate::errors`]). Chacun tient dans un `Failure` de
//! `tresse-core` : moins de 300 caractères, sans caractère de contrôle (test ci-dessous).

/// Erreur de yt-dlp sans traduction connue (son message suit en détail).
pub(crate) const UNKNOWN: &str = "Vidéo impossible à télécharger : yt-dlp a signalé une erreur \
                                  (détail ci-dessous) ; réessayez plus tard.";
/// Arrêt demandé.
pub(crate) const CANCELLED: &str = "Téléchargement arrêté : reprenez-le quand vous voulez.";
/// yt-dlp ne démarre pas.
pub(crate) const SPAWN: &str = "yt-dlp n'a pas pu démarrer : réinstallez les composants vidéo \
                                (Réglages > Vidéos).";
/// Analyse trop longue.
pub(crate) const TIMED_OUT: &str =
    "L'analyse de la page a pris trop de temps : réessayez dans un moment.";
/// Réponse trop volumineuse.
pub(crate) const TOO_LARGE: &str = "La réponse de yt-dlp est trop volumineuse pour être lue.";
/// Réponse illisible.
pub(crate) const UNREADABLE: &str = "La réponse de yt-dlp est illisible : réessayez plus tard.";
/// Écriture impossible.
pub(crate) const DISK: &str =
    "Écriture impossible sur le disque : vérifiez le dossier de destination.";
/// Dossier refusé (`$` dans le chemin).
pub(crate) const UNSUPPORTED_DIRECTORY: &str = "Ce dossier de destination contient le caractère \
                                                $, que yt-dlp remplacerait : choisissez un autre \
                                                dossier.";
/// Aucun fichier produit.
pub(crate) const NO_FILE: &str = "yt-dlp a terminé sans produire de fichier : réessayez, ou \
                                  choisissez une autre qualité.";

#[cfg(test)]
mod tests {
    use tresse_core::{ErrorKind, Failure};

    #[test]
    fn every_message_fits_a_failure() {
        for message in [
            super::UNKNOWN,
            super::CANCELLED,
            super::SPAWN,
            super::TIMED_OUT,
            super::TOO_LARGE,
            super::UNREADABLE,
            super::DISK,
            super::UNSUPPORTED_DIRECTORY,
            super::NO_FILE,
        ] {
            assert!(Failure::new(ErrorKind::Media, message).is_ok(), "{message}");
            assert!(!message.contains("  "), "{message}");
        }
    }
}
