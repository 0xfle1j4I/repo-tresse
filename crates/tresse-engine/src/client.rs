//! Client HTTP (ADR-0004) et redirections suivies à la main (T2.1, T2.2).

use std::fmt;
use std::time::Duration;

use reqwest::header::{self, HeaderMap, HeaderValue};
use reqwest::{Response, StatusCode, Url};
use tresse_core::HttpUrl;

use crate::EngineError;

/// Agent utilisateur par défaut : celui d'un navigateur courant, comme IDM-REA (certains serveurs
/// refusent les clients inconnus).
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
/// Redirections suivies au plus.
pub const MAX_REDIRECTS: usize = 10;

/// Proxy utilisé.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProxyChoice {
    /// Celui du système (variables d'environnement, réglages de Windows).
    #[default]
    System,
    /// Aucun.
    Direct,
    /// Ce proxy, pour tout le trafic.
    Manual(HttpUrl),
}

/// Réglages du client.
#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// Agent utilisateur.
    pub user_agent: String,
    /// Proxy.
    pub proxy: ProxyChoice,
    /// Délai d'établissement d'une connexion.
    pub connect_timeout: Duration,
    /// Délai maximal sans aucune donnée reçue (par lecture, pas sur la durée totale).
    pub read_timeout: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            proxy: ProxyChoice::System,
            connect_timeout: Duration::from_secs(20),
            read_timeout: Duration::from_secs(30),
        }
    }
}

/// Valeur secrète (cookies, identifiants) : jamais affichée dans un journal.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Enveloppe une valeur secrète.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    fn header(&self) -> Option<HeaderValue> {
        let mut value = HeaderValue::from_str(&self.0).ok()?;
        value.set_sensitive(true);
        Some(value)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// Ce qu'il faut pour demander un fichier.
#[derive(Debug, Clone)]
pub struct RequestContext {
    /// Adresse du fichier.
    pub url: HttpUrl,
    /// Page d'où vient le lien (`Referer`).
    pub referer: Option<HttpUrl>,
    /// Cookies du navigateur pour cette origine.
    pub cookie: Option<Secret>,
    /// En-tête `Authorization`.
    pub authorization: Option<Secret>,
    /// Agent utilisateur du navigateur qui a confié le lien (sinon celui de Tresse) : certains
    /// serveurs lient la session à l'agent qui l'a ouverte (BRW-05).
    pub user_agent: Option<String>,
}

impl RequestContext {
    /// Adresse seule, sans en-tête particulier.
    pub fn new(url: HttpUrl) -> Self {
        Self {
            url,
            referer: None,
            cookie: None,
            authorization: None,
            user_agent: None,
        }
    }
}

/// Réponse obtenue après les redirections.
#[derive(Debug)]
pub struct Fetched {
    /// Réponse finale (ni redirection ni erreur de transport).
    pub response: Response,
    /// Adresse finale.
    pub url: HttpUrl,
}

/// Client HTTP du moteur.
#[derive(Debug, Clone)]
pub struct Http {
    client: reqwest::Client,
}

/// Même origine : même schéma, même hôte, même port (port par défaut compris).
pub fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str() == b.host_str()
        && a.port_or_known_default() == b.port_or_known_default()
}

impl Http {
    /// Client de l'ADR-0004 : HTTP/1.1 seul (une connexion TCP par segment), aucune redirection
    /// automatique, aucune décompression, TLS toujours vérifié (aucune option pour le désactiver).
    pub fn new(config: &ClientConfig) -> Result<Self, EngineError> {
        let mut builder = reqwest::Client::builder()
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(config.connect_timeout)
            .read_timeout(config.read_timeout)
            .user_agent(config.user_agent.clone());
        builder = match &config.proxy {
            ProxyChoice::System => builder,
            ProxyChoice::Direct => builder.no_proxy(),
            ProxyChoice::Manual(url) => builder
                .proxy(reqwest::Proxy::all(url.as_str()).map_err(|_| EngineError::InvalidProxy)?),
        };
        let client = builder.build().map_err(EngineError::Network)?;
        Ok(Self { client })
    }

    /// GET avec `extra` (plage, `If-Range`), en suivant au plus 10 redirections vers http(s).
    /// `Cookie` et `Authorization` sont retirés dès qu'une redirection quitte l'origine exacte de
    /// la demande (schéma, hôte, port : BRW-01, BRW-02, NEW-02), et ne reviennent plus.
    pub async fn get(
        &self,
        context: &RequestContext,
        extra: &HeaderMap,
    ) -> Result<Fetched, EngineError> {
        let origin = context.url.as_url().clone();
        let mut current = context.url.clone();
        let mut credentials = true;
        for _ in 0..=MAX_REDIRECTS {
            credentials = credentials && same_origin(&origin, current.as_url());
            let mut request = self
                .client
                .get(current.as_url().clone())
                .headers(extra.clone());
            if let Some(agent) = context
                .user_agent
                .as_deref()
                .and_then(|agent| HeaderValue::from_str(agent).ok())
            {
                request = request.header(header::USER_AGENT, agent);
            }
            if let Some(referer) = &context.referer
                && let Ok(value) = HeaderValue::from_str(referer.as_str())
            {
                request = request.header(header::REFERER, value);
            }
            if credentials {
                if let Some(cookie) = context.cookie.as_ref().and_then(Secret::header) {
                    request = request.header(header::COOKIE, cookie);
                }
                if let Some(auth) = context.authorization.as_ref().and_then(Secret::header) {
                    request = request.header(header::AUTHORIZATION, auth);
                }
            }
            let response = request.send().await.map_err(EngineError::Network)?;
            if !is_redirect(response.status()) {
                return Ok(Fetched {
                    response,
                    url: current,
                });
            }
            let location = response
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(EngineError::BadRedirect)?;
            let next = current
                .as_url()
                .join(location)
                .map_err(|_| EngineError::BadRedirect)?;
            current = HttpUrl::parse(next.as_str()).map_err(|_| EngineError::BadRedirect)?;
        }
        Err(EngineError::TooManyRedirects)
    }
}

const fn is_redirect(status: StatusCode) -> bool {
    matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308)
}

#[cfg(test)]
mod tests {
    use reqwest::Url;

    use super::{Secret, same_origin};

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn new_02_the_origin_is_scheme_host_and_port() {
        let origin = url("https://exemple.org/f.zip");
        assert!(same_origin(&origin, &url("https://exemple.org:443/autre")));
        assert!(same_origin(&origin, &url("https://EXEMPLE.org/autre")));
        // Passage de https à http : même hôte, autre schéma.
        assert!(!same_origin(&origin, &url("http://exemple.org/f.zip")));
        assert!(!same_origin(
            &origin,
            &url("https://exemple.org:8443/f.zip")
        ));
        assert!(!same_origin(&origin, &url("https://cdn.exemple.org/f.zip")));
    }

    #[test]
    fn a_secret_never_appears_in_debug_output() {
        let secret = Secret::new("session=abc123");
        assert_eq!(format!("{secret:?}"), "Secret(***)");
    }
}
