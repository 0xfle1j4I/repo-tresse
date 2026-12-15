//! Sonde du serveur (T2.3) : `GET Range: bytes=0-0`. Le corps d'une réponse partielle (un octet)
//! est lu, pour que la connexion retourne au pool et serve au transfert (B-05) ; celui d'une
//! réponse complète (serveur sans plages) ne l'est jamais.

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use tresse_core::content_disposition::{self, Disposition};
use tresse_core::{ByteCount, FileName, HttpUrl, RangeSupport};

use crate::EngineError;
use crate::client::{Http, RequestContext};

/// Ce que la sonde a appris du fichier distant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    /// Adresse finale, après les redirections.
    pub url: HttpUrl,
    /// Taille, si le serveur la donne.
    pub size: Option<ByteCount>,
    /// Plages acceptées ?
    pub ranges: RangeSupport,
    /// Validateur pour `If-Range` : `ETag` fort, sinon `Last-Modified`.
    pub validator: Option<String>,
    /// Nom proposé : `Content-Disposition`, sinon dernier segment de l'adresse finale.
    pub file_name: Option<FileName>,
    /// Le nom vient du serveur (`Content-Disposition`).
    pub name_from_server: bool,
    /// Le fichier voulu est lui-même une page HTML (proposée en pièce jointe, ENG-09).
    pub html: bool,
}

/// Corps lu au plus pour rendre la connexion : une réponse à `bytes=0-0` tient en un octet (206)
/// ou en quelques-uns (416) ; au-delà, ou trop lent, la connexion est simplement fermée.
const MAX_DRAINED: usize = 16 * 1024;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// Interroge le serveur.
pub async fn probe(http: &Http, context: &RequestContext) -> Result<RemoteFile, EngineError> {
    let mut extra = HeaderMap::new();
    extra.insert(header::RANGE, HeaderValue::from_static("bytes=0-0"));
    let mut fetched = http.get(context, &extra).await?;
    let remote = read_answer(&fetched)?;
    if remote.ranges == RangeSupport::Supported {
        let _ = tokio::time::timeout(DRAIN_TIMEOUT, drain(&mut fetched.response)).await;
    }
    Ok(remote)
}

/// Lit le petit corps d'une réponse partielle, sans dépasser `MAX_DRAINED`.
async fn drain(response: &mut reqwest::Response) {
    let mut read = 0_usize;
    while read <= MAX_DRAINED {
        match response.chunk().await {
            Ok(Some(chunk)) => read = read.saturating_add(chunk.len()),
            Ok(None) | Err(_) => return,
        }
    }
}

fn read_answer(fetched: &crate::client::Fetched) -> Result<RemoteFile, EngineError> {
    let response = &fetched.response;
    let status = response.status();
    let headers = response.headers();
    let (size, ranges) = match status {
        StatusCode::PARTIAL_CONTENT => (
            content_range_total(headers)
                .ok_or(EngineError::UnexpectedRange)?
                .known(),
            RangeSupport::Supported,
        ),
        // Plage 0-0 impossible : fichier vide (ENG-10).
        StatusCode::RANGE_NOT_SATISFIABLE
            if content_range_total(headers) == Some(Total::Known(0)) =>
        {
            (Some(0), RangeSupport::Supported)
        }
        StatusCode::OK => (content_length(headers), RangeSupport::Unsupported),
        other => {
            return Err(EngineError::Http {
                status: other.as_u16(),
            });
        }
    };
    let disposition =
        text(headers, &header::CONTENT_DISPOSITION).and_then(content_disposition::parse);
    let attachment = disposition
        .as_ref()
        .is_some_and(|d| d.disposition == Disposition::Attachment);
    // Une page web n'est jamais enregistrée à la place du fichier, sauf proposée en pièce jointe
    // (ENG-08, ENG-09).
    if is_html(headers) && !attachment {
        return Err(EngineError::WebPage);
    }
    let server_name = disposition
        .and_then(|d| d.file_name)
        .map(|name| FileName::sanitize(&name));
    let name_from_server = server_name.is_some();
    let file_name = server_name.or_else(|| {
        content_disposition::last_path_segment(fetched.url.as_url().path())
            .map(|name| FileName::sanitize(&name))
    });
    Ok(RemoteFile {
        url: fetched.url.clone(),
        size: size.map(ByteCount::new),
        ranges,
        validator: validator(headers),
        file_name,
        name_from_server,
        html: is_html(headers),
    })
}

fn text<'a>(headers: &'a HeaderMap, name: &header::HeaderName) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// Taille annoncée par `Content-Range`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Total {
    /// `bytes a-b/total`.
    Known(u64),
    /// `bytes a-b/*`.
    Unknown,
}

impl Total {
    const fn known(self) -> Option<u64> {
        match self {
            Self::Known(total) => Some(total),
            Self::Unknown => None,
        }
    }
}

/// Taille de `Content-Range`, ou `None` sans en-tête lisible.
fn content_range_total(headers: &HeaderMap) -> Option<Total> {
    let value = text(headers, &header::CONTENT_RANGE)?;
    let total = value
        .trim()
        .strip_prefix("bytes")?
        .trim()
        .rsplit('/')
        .next()?;
    if total == "*" {
        Some(Total::Unknown)
    } else {
        total.parse().ok().map(Total::Known)
    }
}

/// Début annoncé par `Content-Range` (`bytes a-b/total`).
pub(crate) fn content_range_start(headers: &HeaderMap) -> Option<u64> {
    let value = text(headers, &header::CONTENT_RANGE)?;
    let range = value.trim().strip_prefix("bytes")?.trim();
    range.split('-').next()?.parse().ok()
}

fn content_length(headers: &HeaderMap) -> Option<u64> {
    text(headers, &header::CONTENT_LENGTH)?.parse().ok()
}

pub(crate) fn is_html(headers: &HeaderMap) -> bool {
    text(headers, &header::CONTENT_TYPE).is_some_and(|value| {
        let media = value.split(';').next().unwrap_or_default().trim();
        media.eq_ignore_ascii_case("text/html")
            || media.eq_ignore_ascii_case("application/xhtml+xml")
    })
}

/// `ETag` fort, sinon `Last-Modified` (un `ETag` faible ne vaut rien pour `If-Range`).
fn validator(headers: &HeaderMap) -> Option<String> {
    let strong = text(headers, &header::ETAG).filter(|etag| !etag.starts_with("W/"));
    strong
        .or_else(|| text(headers, &header::LAST_MODIFIED))
        .filter(|value| value.len() <= 512)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use reqwest::header::{self, HeaderMap, HeaderValue};

    use super::{Total, content_range_start, content_range_total, is_html, validator};

    fn headers(pairs: &[(header::HeaderName, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(name.clone(), HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn content_range_gives_the_total_and_the_start() {
        let h = headers(&[(header::CONTENT_RANGE, "bytes 0-0/4187593113")]);
        assert_eq!(content_range_total(&h), Some(Total::Known(4_187_593_113)));
        assert_eq!(content_range_start(&h), Some(0));
        let unknown = headers(&[(header::CONTENT_RANGE, "bytes 10-19/*")]);
        assert_eq!(content_range_total(&unknown), Some(Total::Unknown));
        assert_eq!(content_range_start(&unknown), Some(10));
        let empty = headers(&[(header::CONTENT_RANGE, "bytes */0")]);
        assert_eq!(content_range_total(&empty), Some(Total::Known(0)));
        assert_eq!(content_range_total(&headers(&[])), None);
    }

    #[test]
    fn only_a_strong_etag_or_a_date_validates_a_resumption() {
        let strong = headers(&[(header::ETAG, "\"abc\""), (header::LAST_MODIFIED, "date")]);
        assert_eq!(validator(&strong).as_deref(), Some("\"abc\""));
        let weak = headers(&[(header::ETAG, "W/\"abc\""), (header::LAST_MODIFIED, "date")]);
        assert_eq!(validator(&weak).as_deref(), Some("date"));
        assert_eq!(validator(&headers(&[(header::ETAG, "W/\"abc\"")])), None);
    }

    #[test]
    fn html_is_recognised_with_or_without_parameters() {
        assert!(is_html(&headers(&[(
            header::CONTENT_TYPE,
            "text/html; charset=utf-8"
        )])));
        assert!(is_html(&headers(&[(header::CONTENT_TYPE, "TEXT/HTML")])));
        assert!(!is_html(&headers(&[(
            header::CONTENT_TYPE,
            "application/pdf"
        )])));
        assert!(!is_html(&headers(&[])));
    }
}
