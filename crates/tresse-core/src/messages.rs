//! Messages d'échec en français : le seul endroit où ce que le moteur a constaté devient un texte
//! pour l'utilisateur (`docs/03-methodologie.md`, 6.2). La partie avant les deux-points est courte :
//! l'interface l'affiche seule dans la pastille d'état ("Échec : fichier introuvable...").

use crate::{ErrorKind, ObservedError};

/// Explication d'un échec, prête à afficher.
pub fn describe(observed: ObservedError) -> String {
    match observed {
        ObservedError::HttpStatus(status) => http_message(status),
        ObservedError::HostNotFound => {
            "Serveur introuvable : vérifiez l'adresse et votre connexion Internet.".to_owned()
        }
        ObservedError::ConnectionLost => "Connexion au serveur impossible ou coupée : vérifiez \
             votre connexion Internet ; la reprise repartira de là où elle s'est arrêtée."
            .to_owned(),
        ObservedError::Tls => {
            "Connexion sécurisée impossible : le certificat du serveur a été refusé.".to_owned()
        }
        ObservedError::Stalled => "Le serveur ne répond plus : il est peut-être surchargé, ou la \
             connexion est instable."
            .to_owned(),
        ObservedError::DiskFull => {
            "Le disque est plein : libérez de la place, puis reprenez le téléchargement.".to_owned()
        }
        ObservedError::DiskWrite => "Écriture impossible sur le disque : vérifiez les droits du \
             dossier de destination."
            .to_owned(),
        ObservedError::Explained(kind) => explained(kind).to_owned(),
    }
}

fn http_message(status: u16) -> String {
    match ErrorKind::from_http_status(status) {
        ErrorKind::NotFound => format!(
            "Fichier introuvable sur le serveur (erreur {status}) : vérifiez l'adresse, ou relancez \
             le téléchargement depuis la page d'origine."
        ),
        ErrorKind::Forbidden => format!(
            "Accès refusé par le serveur (erreur {status}) : le lien a sans doute expiré ; relancez \
             le téléchargement depuis la page d'origine."
        ),
        ErrorKind::Busy => format!(
            "Serveur saturé (erreur {status}) : réessayez plus tard, ou réduisez le nombre de \
             connexions par fichier dans les réglages."
        ),
        ErrorKind::Timeout => {
            format!("Le serveur ne répond plus (erreur {status}) : il est peut-être surchargé.")
        }
        ErrorKind::Server => format!(
            "Erreur du serveur (erreur {status}) : le problème ne vient pas de votre ordinateur ; \
             réessayez dans quelques minutes."
        ),
        _ => format!(
            "Réponse inattendue du serveur (erreur {status}) : réessayez ; si l'erreur revient, \
             relancez le téléchargement depuis la page d'origine."
        ),
    }
}

const fn explained(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::Forbidden => {
            "Le serveur renvoie une page web au lieu du fichier : le lien a sans doute expiré ; \
             relancez le téléchargement depuis la page d'origine."
        }
        ErrorKind::Busy => {
            "Le serveur refuse pour l'instant la reprise : nouvelle tentative un peu plus tard."
        }
        ErrorKind::Media => {
            "Vidéo impossible à télécharger : mettre à jour les composants vidéo (Réglages) règle \
             souvent le problème."
        }
        ErrorKind::Cancelled => "Téléchargement arrêté : reprenez-le quand vous voulez.",
        ErrorKind::Connection => "Connexion au serveur coupée : vérifiez votre connexion Internet.",
        ErrorKind::Timeout => "Le serveur ne répond plus : il est peut-être surchargé.",
        ErrorKind::Server => "Erreur du serveur : réessayez dans quelques minutes.",
        ErrorKind::NotFound => "Fichier introuvable sur le serveur : vérifiez l'adresse.",
        ErrorKind::Disk => {
            "Écriture impossible sur le disque : vérifiez le dossier de destination."
        }
        ErrorKind::Content => {
            "Réponse inattendue du serveur : il renvoie une page web ou un autre fichier ; relancez \
             le téléchargement depuis la page d'origine."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::describe;
    use crate::{ErrorKind, Failure, ObservedError};

    const KINDS: [ErrorKind; 10] = [
        ErrorKind::Connection,
        ErrorKind::Timeout,
        ErrorKind::Server,
        ErrorKind::Busy,
        ErrorKind::Forbidden,
        ErrorKind::NotFound,
        ErrorKind::Disk,
        ErrorKind::Content,
        ErrorKind::Media,
        ErrorKind::Cancelled,
    ];

    #[test]
    fn every_observation_has_a_short_reason_then_an_explanation() {
        let mut observed: Vec<ObservedError> = [200, 301, 401, 403, 404, 408, 410, 429, 500, 503]
            .into_iter()
            .map(ObservedError::HttpStatus)
            .collect();
        observed.extend([
            ObservedError::HostNotFound,
            ObservedError::ConnectionLost,
            ObservedError::Tls,
            ObservedError::Stalled,
            ObservedError::DiskFull,
            ObservedError::DiskWrite,
        ]);
        observed.extend(KINDS.map(ObservedError::Explained));
        for case in observed {
            let message = describe(case);
            let (reason, rest) = message.split_once(" : ").unwrap_or_default();
            assert!(!reason.is_empty() && reason.len() <= 60, "{message}");
            assert!(!rest.is_empty() && !message.contains("  "), "{message}");
            // Toujours accepté comme message d'échec du domaine.
            assert!(Failure::new(case.kind(), &message).is_ok(), "{message}");
        }
        assert!(describe(ObservedError::HttpStatus(404)).contains("erreur 404"));
    }

    #[test]
    fn each_http_status_gets_the_reason_of_its_family() {
        for (status, reason) in [
            (404, "Fichier introuvable"),
            (410, "Fichier introuvable"),
            (401, "Accès refusé"),
            (403, "Accès refusé"),
            (429, "Serveur saturé"),
            (503, "Serveur saturé"),
            (408, "Le serveur ne répond plus"),
            (500, "Erreur du serveur"),
            (200, "Réponse inattendue"),
        ] {
            let message = describe(ObservedError::HttpStatus(status));
            assert!(message.starts_with(reason), "{status} : {message}");
            assert!(message.contains(&format!("erreur {status}")), "{message}");
        }
    }
}
