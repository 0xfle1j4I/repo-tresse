//! Erreurs du moteur (une seule énumération pour la crate, section 6.2).

use tresse_core::{ErrorKind, ObservedError};

/// Erreur du moteur. Interne : l'utilisateur voit le message de la nature d'erreur, jamais ce texte.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EngineError {
    /// Réponse HTTP d'échec.
    #[error("le serveur a répondu {status}")]
    Http {
        /// Statut.
        status: u16,
    },
    /// Connexion impossible, refusée, réinitialisée ou fermée en route.
    #[error("connexion impossible ou coupée")]
    Network(#[source] reqwest::Error),
    /// Plus aucune donnée reçue dans le délai.
    #[error("le serveur ne répond plus")]
    Stalled,
    /// Plus de 10 redirections, ou une boucle.
    #[error("trop de redirections")]
    TooManyRedirects,
    /// Redirection vers une adresse illisible ou non http(s).
    #[error("redirection vers une adresse non prise en charge")]
    BadRedirect,
    /// Une page web a été renvoyée à la place du fichier.
    #[error("page web au lieu du fichier")]
    WebPage,
    /// Page web à la place du fichier après un début réussi : lien expiré (REL-03).
    #[error("lien expiré : page web au lieu de la suite du fichier")]
    ExpiredLink,
    /// Plage d'octets inattendue (début différent, réponse 200 sans validateur).
    #[error("plage d'octets inattendue")]
    UnexpectedRange,
    /// Le fichier a changé sur le serveur (`If-Range` refusé) : tout est à reprendre (NEW-03).
    #[error("le fichier a changé sur le serveur")]
    FileChanged,
    /// Le serveur refuse les plages alors qu'une reprise était en cours (REL-02).
    #[error("le serveur refuse momentanément la reprise")]
    ResumeRefused,
    /// Écriture ou fichier impossible.
    #[error("écriture disque impossible")]
    Disk(#[source] std::io::Error),
    /// Disque plein, constaté à l'écriture ou avant la préallocation (NEW-15).
    #[error("disque plein")]
    DiskFull,
    /// Arrêté par l'utilisateur (pause).
    #[error("arrêté")]
    Cancelled,
    /// Proxy manuel illisible.
    #[error("proxy invalide")]
    InvalidProxy,
    /// Plus aucune connexion n'avance et des segments restent à télécharger.
    #[error("plus aucune connexion ne progresse")]
    NoProgress,
    /// Petit document plus grand que prévu (`Engine::fetch_document`).
    #[error("réponse trop grande")]
    TooLarge,
}

impl EngineError {
    /// Ce qui a été constaté, pour le classement du domaine (ERR-01, ERR-02).
    pub fn observed(&self) -> ObservedError {
        match self {
            Self::Http { status } => ObservedError::HttpStatus(*status),
            Self::Network(error) if error.is_timeout() => ObservedError::Stalled,
            Self::Network(_) | Self::InvalidProxy => ObservedError::ConnectionLost,
            Self::Stalled | Self::NoProgress => ObservedError::Stalled,
            Self::TooManyRedirects
            | Self::BadRedirect
            | Self::WebPage
            | Self::UnexpectedRange
            | Self::FileChanged
            | Self::TooLarge => ObservedError::Explained(ErrorKind::Content),
            Self::ExpiredLink => ObservedError::Explained(ErrorKind::Forbidden),
            Self::ResumeRefused => ObservedError::Explained(ErrorKind::Busy),
            Self::Disk(_) => ObservedError::DiskWrite,
            Self::DiskFull => ObservedError::DiskFull,
            Self::Cancelled => ObservedError::Explained(ErrorKind::Cancelled),
        }
    }

    /// Nature de l'erreur.
    pub fn kind(&self) -> ErrorKind {
        self.observed().kind()
    }

    /// Disque plein, d'après l'erreur système (ENOSPC, `ERROR_DISK_FULL`).
    pub(crate) fn from_io(error: std::io::Error) -> Self {
        if error.kind() == std::io::ErrorKind::StorageFull {
            Self::DiskFull
        } else {
            Self::Disk(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use tresse_core::ErrorKind;

    use super::EngineError;

    #[tokio::test]
    async fn a_network_timeout_is_a_silent_server_and_a_refusal_a_lost_connection() {
        use tresse_core::ObservedError;
        // Écoute sans jamais répondre : délai dépassé.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(200))
            .build()
            .unwrap();
        let url = format!("http://{}/", silent.local_addr().unwrap());
        let timeout = client.get(&url).send().await.unwrap_err();
        assert!(timeout.is_timeout());
        assert_eq!(
            EngineError::Network(timeout).observed(),
            ObservedError::Stalled
        );
        // Port fermé : connexion refusée, pas un délai dépassé. Windows ne la refuse qu'après
        // quelques nouvelles tentatives (environ 2 s) : délai large pour ce client.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", closed.local_addr().unwrap());
        drop(closed);
        let patient = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap();
        let refused = patient.get(&url).send().await.unwrap_err();
        assert!(!refused.is_timeout());
        assert_eq!(
            EngineError::Network(refused).observed(),
            ObservedError::ConnectionLost
        );
        drop(silent);
    }

    #[test]
    fn engine_errors_take_the_nature_of_the_domain() {
        assert_eq!(
            EngineError::Http { status: 404 }.kind(),
            ErrorKind::NotFound
        );
        assert_eq!(EngineError::Http { status: 503 }.kind(), ErrorKind::Busy);
        assert_eq!(EngineError::Stalled.kind(), ErrorKind::Timeout);
        assert_eq!(EngineError::ExpiredLink.kind(), ErrorKind::Forbidden);
        assert_eq!(EngineError::DiskFull.kind(), ErrorKind::Disk);
        assert!(!EngineError::DiskFull.kind().is_transient());
        assert_eq!(EngineError::ResumeRefused.kind(), ErrorKind::Busy);
        assert_eq!(EngineError::Cancelled.kind(), ErrorKind::Cancelled);
        let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
        assert!(matches!(EngineError::from_io(full), EngineError::DiskFull));
    }
}
