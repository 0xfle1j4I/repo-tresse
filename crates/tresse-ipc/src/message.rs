//! Messages de l'extension (et d'une seconde instance de l'application), validés et bornés avant
//! d'atteindre le service (BRW-05, BRW-06, BRW-07, NEW-08).

use serde::{Deserialize, Serialize};

use crate::IpcError;
use crate::frame::{MAX_LINKS_REQUEST, MAX_REPLY, MAX_REQUEST};

/// Longueur maximale d'une adresse (`docs/03-methodologie.md`, 3.4).
pub const MAX_URL: usize = 32 * 1024;
/// Liens d'une page, au plus.
pub const MAX_LINKS: usize = 5000;
const MAX_COOKIES: usize = 64 * 1024;
const MAX_TITLE: usize = 2048;
const MAX_NAME: usize = 1024;
const MAX_MIME: usize = 256;
const MAX_USER_AGENT: usize = 1024;
const MAX_ARGS: usize = 64;

/// Fichier intercepté ou lien choisi dans le menu contextuel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DownloadRequest {
    /// Adresse du fichier.
    pub url: String,
    /// Page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    /// Nom proposé par le navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Type annoncé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    /// Taille annoncée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// Cookies du site visé (jamais enregistrés sur le disque, NEW-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookies: Option<String>,
    /// Agent utilisateur du navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

/// Vidéo d'une page (fenêtre vidéo de l'application) : jamais de cookies (BRW-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaRequest {
    /// Page ou flux.
    pub url: String,
    /// Page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    /// Titre de la page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_title: Option<String>,
    /// Nom proposé, sans extension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Agent utilisateur du navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

/// Vidéo à analyser d'avance (bouton apparu sur un lecteur) : sans cookies (NEW-09), sans lancer
/// l'application (BRW-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrepareRequest {
    /// Page ou flux.
    pub url: String,
    /// Page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    /// Agent utilisateur du navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

/// Un lien d'une page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Link {
    /// Adresse.
    pub url: String,
    /// Texte du lien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Liens d'une page (fenêtre Liens).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinksRequest {
    /// Liens (5 000 au plus).
    pub links: Vec<Link>,
    /// Page d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    /// Titre de la page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_title: Option<String>,
    /// Agent utilisateur du navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

/// Seconde instance de l'application : ramener la fenêtre principale (UI-08).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivateRequest {
    /// Arguments de la seconde instance (une adresse à télécharger, par exemple).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

/// Message reçu par l'application (union étiquetée par `type`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BrowserRequest {
    /// L'application tourne-t-elle ? (fenêtre de l'extension ; ne la lance jamais, BRW-10).
    Ping,
    /// Fichier à télécharger.
    Download(DownloadRequest),
    /// Vidéo d'une page.
    Media(MediaRequest),
    /// Analyse anticipée d'une vidéo.
    Prepare(PrepareRequest),
    /// Liens d'une page.
    Links(LinksRequest),
    /// Seconde instance.
    Activate(ActivateRequest),
}

/// Contexte du navigateur rejoué par l'application (BRW-05).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RequestHeaders {
    /// `Referer`.
    pub referer: Option<String>,
    /// `Cookie` (fichiers interceptés seulement, BRW-07).
    pub cookie: Option<String>,
    /// `User-Agent`.
    pub user_agent: Option<String>,
}

impl std::fmt::Debug for RequestHeaders {
    // Les cookies ne s'affichent jamais, même dans un journal de débogage (NEW-14).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestHeaders")
            .field("referer", &self.referer.as_ref().map(|_| "..."))
            .field("cookie", &self.cookie.as_ref().map(|_| "(masqué)"))
            .field("user_agent", &self.user_agent)
            .finish()
    }
}

/// Réponse de l'application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(optional_fields))]
#[serde(rename_all = "camelCase")]
pub struct BrowserReply {
    /// Demande acceptée.
    pub ok: bool,
    /// L'application tourne (réponse à `ping`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<bool>,
    /// Explication d'un refus, en français.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl BrowserReply {
    /// Acceptée ; `running` : l'application tourne.
    pub const fn ok(running: bool) -> Self {
        Self {
            ok: true,
            running: Some(running),
            error: None,
        }
    }

    /// Refusée, avec une explication pour l'utilisateur.
    pub fn refused(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            running: None,
            error: Some(message.into()),
        }
    }

    /// JSON de la réponse (toujours sous la limite de Chrome : message borné).
    pub fn to_json(&self) -> Vec<u8> {
        let mut bytes = serde_json::to_vec(self).unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
        if bytes.len() > MAX_REPLY {
            bytes = b"{\"ok\":false}".to_vec();
        }
        bytes
    }
}

fn check_text(value: Option<&String>, max: usize, field: &'static str) -> Result<(), IpcError> {
    match value {
        Some(text) if text.len() > max => Err(IpcError::FieldTooLong(field)),
        _ => Ok(()),
    }
}

/// Adresse http(s) bornée, sans espace ni caractère de contrôle (contrôle strict dans le service).
fn check_url(url: &str) -> Result<(), IpcError> {
    if url.len() > MAX_URL {
        return Err(IpcError::FieldTooLong("url"));
    }
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let web = lower.starts_with("https://") || lower.starts_with("http://");
    if !web || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(IpcError::UnsafeUrl);
    }
    Ok(())
}

/// Page d'origine : gardée si c'est une adresse web, oubliée sinon (jamais une raison de refuser).
fn web_or_none(referrer: &mut Option<String>) {
    if referrer.as_deref().is_some_and(|r| check_url(r).is_err()) {
        *referrer = None;
    }
}

impl BrowserRequest {
    /// Lit et valide une requête reçue dans une trame (`bytes` <= 8 Mio, 1 Mio hors liste de liens).
    pub fn parse(bytes: &[u8]) -> Result<Self, IpcError> {
        if bytes.len() > MAX_LINKS_REQUEST {
            return Err(IpcError::TooLarge {
                len: bytes.len(),
                max: MAX_LINKS_REQUEST,
            });
        }
        let mut request: Self = serde_json::from_slice(bytes).map_err(|_| IpcError::Malformed)?;
        if bytes.len() > MAX_REQUEST && !matches!(request, Self::Links(_)) {
            return Err(IpcError::TooLarge {
                len: bytes.len(),
                max: MAX_REQUEST,
            });
        }
        request.validate()?;
        Ok(request)
    }

    fn validate(&mut self) -> Result<(), IpcError> {
        match self {
            Self::Ping => {}
            Self::Download(download) => {
                check_url(&download.url)?;
                web_or_none(&mut download.referrer);
                check_text(download.file_name.as_ref(), MAX_NAME, "fileName")?;
                check_text(download.mime.as_ref(), MAX_MIME, "mime")?;
                check_text(download.cookies.as_ref(), MAX_COOKIES, "cookies")?;
                check_text(download.user_agent.as_ref(), MAX_USER_AGENT, "userAgent")?;
            }
            Self::Media(media) => {
                check_url(&media.url)?;
                web_or_none(&mut media.referrer);
                check_text(media.page_title.as_ref(), MAX_TITLE, "pageTitle")?;
                check_text(media.file_name.as_ref(), MAX_NAME, "fileName")?;
                check_text(media.user_agent.as_ref(), MAX_USER_AGENT, "userAgent")?;
            }
            Self::Prepare(prepare) => {
                check_url(&prepare.url)?;
                web_or_none(&mut prepare.referrer);
                check_text(prepare.user_agent.as_ref(), MAX_USER_AGENT, "userAgent")?;
            }
            Self::Links(links) => {
                if links.links.len() > MAX_LINKS {
                    return Err(IpcError::TooManyLinks(links.links.len()));
                }
                // Liens non web (mailto:, javascript:, magnet:) écartés, pas refusés en bloc.
                links.links.retain(|link| check_url(&link.url).is_ok());
                for link in &links.links {
                    check_text(link.text.as_ref(), MAX_NAME, "text")?;
                }
                web_or_none(&mut links.referrer);
                check_text(links.page_title.as_ref(), MAX_TITLE, "pageTitle")?;
                check_text(links.user_agent.as_ref(), MAX_USER_AGENT, "userAgent")?;
            }
            Self::Activate(activate) => {
                if activate.args.len() > MAX_ARGS {
                    return Err(IpcError::FieldTooLong("args"));
                }
                for arg in &activate.args {
                    check_text(Some(arg), MAX_URL, "args")?;
                }
            }
        }
        Ok(())
    }

    /// En-têtes à rejouer : cookies pour un fichier intercepté seulement (BRW-05, BRW-07, NEW-09).
    pub fn headers(&self) -> RequestHeaders {
        match self {
            Self::Download(download) => RequestHeaders {
                referer: download.referrer.clone(),
                cookie: download.cookies.clone().filter(|c| !c.trim().is_empty()),
                user_agent: download.user_agent.clone(),
            },
            Self::Media(media) => RequestHeaders {
                referer: media.referrer.clone(),
                cookie: None,
                user_agent: media.user_agent.clone(),
            },
            Self::Prepare(prepare) => RequestHeaders {
                referer: prepare.referrer.clone(),
                cookie: None,
                user_agent: prepare.user_agent.clone(),
            },
            Self::Links(links) => RequestHeaders {
                referer: links.referrer.clone(),
                cookie: None,
                user_agent: links.user_agent.clone(),
            },
            Self::Ping | Self::Activate(_) => RequestHeaders::default(),
        }
    }

    /// Ne doit pas lancer l'application quand elle ne tourne pas (BRW-10).
    pub const fn spares_the_application(&self) -> bool {
        matches!(self, Self::Ping | Self::Prepare(_))
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserReply, BrowserRequest, MAX_LINKS};
    use crate::IpcError;

    fn parse(json: &str) -> Result<BrowserRequest, IpcError> {
        BrowserRequest::parse(json.as_bytes())
    }

    #[test]
    fn brw_05_request_turns_browser_context_into_headers() {
        let request = parse(
            r#"{"type":"download","url":"https://cdn.exemple.org/a.iso","referrer":"https://exemple.org/page",
               "cookies":"session=abc","userAgent":"Mozilla/5.0","fileName":"a.iso","size":12}"#,
        )
        .unwrap();
        let headers = request.headers();
        assert_eq!(headers.referer.as_deref(), Some("https://exemple.org/page"));
        assert_eq!(headers.cookie.as_deref(), Some("session=abc"));
        assert_eq!(headers.user_agent.as_deref(), Some("Mozilla/5.0"));
        // Jamais de cookie dans un affichage de débogage.
        assert!(!format!("{headers:?}").contains("abc"));
    }

    #[test]
    fn brw_06_rejects_invalid_messages_and_unsafe_urls() {
        for json in [
            "",
            "[]",
            r#"{"type":"inconnu"}"#,
            r#"{"type":"download"}"#,
            r#"{"type":"download","url":"https://a.org/f","champ":"inconnu"}"#,
            r#"{"type":"torrent","url":"magnet:?xt=urn:btih:abc"}"#,
        ] {
            assert!(matches!(parse(json), Err(IpcError::Malformed)), "{json}");
        }
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "magnet:?xt=urn:btih:abc",
            "ftp://a.org/f",
            "https://a.org/un espace",
            "blob:https://a.org/x",
        ] {
            let json = format!(r#"{{"type":"download","url":"{url}"}}"#);
            assert!(matches!(parse(&json), Err(IpcError::UnsafeUrl)), "{url}");
        }
        // Une page d'origine non web est oubliée, pas une raison de refuser.
        let request = parse(
            r#"{"type":"download","url":"HTTPS://a.org/f.zip","referrer":"chrome://newtab"}"#,
        )
        .unwrap();
        assert_eq!(request.headers().referer, None);
    }

    #[test]
    fn brw_07_media_downloads_get_referrer_but_never_cookies() {
        // Un message vidéo ne peut même pas porter de cookies (champ inconnu).
        assert!(
            parse(r#"{"type":"media","url":"https://www.youtube.com/watch?v=x","cookies":"s=1"}"#)
                .is_err()
        );
        let request = parse(
            r#"{"type":"media","url":"https://www.youtube.com/watch?v=x","referrer":"https://www.youtube.com/","pageTitle":"Titre"}"#,
        )
        .unwrap();
        let headers = request.headers();
        assert_eq!(headers.cookie, None);
        assert_eq!(headers.referer.as_deref(), Some("https://www.youtube.com/"));
    }

    #[test]
    fn new_09_early_analysis_never_carries_cookies() {
        assert!(matches!(
            parse(
                r#"{"type":"prepare","url":"https://www.youtube.com/watch?v=x","cookies":"s=1"}"#
            ),
            Err(IpcError::Malformed)
        ));
        let request =
            parse(r#"{"type":"prepare","url":"https://www.youtube.com/watch?v=x"}"#).unwrap();
        assert_eq!(request.headers().cookie, None);
    }

    #[test]
    fn new_08_links_are_bounded_and_filtered() {
        let link = r#"{"url":"https://a.org/f.zip","text":"F"}"#;
        let many = vec![link; MAX_LINKS + 1].join(",");
        let json = format!(r#"{{"type":"links","links":[{many}]}}"#);
        assert!(matches!(parse(&json), Err(IpcError::TooManyLinks(_))));
        let mixed = r#"{"type":"links","links":[{"url":"https://a.org/f.zip"},{"url":"mailto:x@a.org"},{"url":"magnet:?xt=urn:btih:1"}]}"#;
        match parse(mixed).unwrap() {
            BrowserRequest::Links(links) => assert_eq!(links.links.len(), 1),
            other => panic!("{other:?}"),
        }
        // Hors liste de liens, une requête de plus de 1 Mio est refusée.
        let big = format!(
            r#"{{"type":"download","url":"https://a.org/f","fileName":"{}"}}"#,
            "a".repeat(1024 * 1024)
        );
        assert!(matches!(parse(&big), Err(IpcError::TooLarge { .. })));
    }

    #[test]
    fn brw_10_ping_and_prepare_never_start_the_application() {
        assert!(
            parse(r#"{"type":"ping"}"#)
                .unwrap()
                .spares_the_application()
        );
        assert!(
            parse(r#"{"type":"prepare","url":"https://www.youtube.com/watch?v=x"}"#)
                .unwrap()
                .spares_the_application()
        );
        assert!(
            !parse(r#"{"type":"download","url":"https://a.org/f.zip"}"#)
                .unwrap()
                .spares_the_application()
        );
    }

    #[test]
    fn replies_are_compact_json() {
        assert_eq!(
            String::from_utf8(BrowserReply::ok(false).to_json()).unwrap(),
            r#"{"ok":true,"running":false}"#
        );
        assert_eq!(
            String::from_utf8(BrowserReply::refused("Non.").to_json()).unwrap(),
            r#"{"ok":false,"error":"Non."}"#
        );
    }
}
