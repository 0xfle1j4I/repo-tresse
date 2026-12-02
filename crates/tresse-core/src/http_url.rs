//! Adresse http ou https analysée une fois pour toutes à la frontière.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use url::{Host, Url};

use crate::CoreError;
use crate::text::{is_bidi_control, is_control};

/// Adresse absolue http ou https, de 32 Kio au plus, sans caractère de contrôle, de direction ni
/// d'espacement.
///
/// La forme gardée est celle normalisée par l'analyseur WHATWG de la crate `url` : schéma et hôte
/// en minuscules, hôte international en punycode, caractères non ASCII du chemin encodés.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HttpUrl(Url);

impl HttpUrl {
    /// Longueur maximale, en octets, de l'adresse reçue comme de sa forme normalisée (l'encodage
    /// des caractères non ASCII peut l'allonger).
    pub const MAX_LEN: usize = 32 * 1024;

    /// Analyse une adresse reçue (navigateur, saisie, presse-papiers).
    ///
    /// Les espaces ne sont pas retirés : l'appelant nettoie une saisie avant, pour que l'adresse
    /// gardée soit exactement celle qui a été validée.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        check_len(text.len())?;
        if text
            .chars()
            .any(|c| is_control(c) || is_bidi_control(c) || c.is_whitespace())
        {
            return Err(CoreError::UrlForbiddenCharacter);
        }
        let url = Url::parse(text).map_err(CoreError::UrlUnparsable)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(CoreError::UrlUnsupportedScheme);
        }
        check_len(url.as_str().len())?;
        Ok(Self(url))
    }

    /// Forme normalisée.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Hôte (nom en minuscules et en punycode, ou adresse IP ; IPv6 entre crochets).
    pub fn host(&self) -> &str {
        // Une adresse http(s) analysée a toujours un hôte (règle WHATWG des schémas spéciaux).
        self.0.host_str().unwrap_or_default()
    }

    /// Adresse analysée, pour le client HTTP.
    pub fn as_url(&self) -> &Url {
        &self.0
    }

    /// Forme à montrer dans un journal ou une marque Web (P11, NEW-07, NEW-14).
    pub const fn redacted(&self) -> RedactedUrl<'_> {
        RedactedUrl(self)
    }

    /// Connexion non chiffrée (`http:`) : le contenu peut être lu ou modifié en route (modèle de
    /// menaces, T17).
    pub fn is_unencrypted(&self) -> bool {
        self.0.scheme() == "http"
    }

    /// Adresse de cette machine ou du réseau local (modèle de menaces, T31) : nom réservé à un usage
    /// local (`localhost`, `.local`, `.lan`, `.home.arpa`, `.internal`), nom sans point (complété
    /// par le réseau local), ou adresse IP de bouclage, privée, de lien local, partagée
    /// (100.64.0.0/10) ou non spécifiée. Le nom n'est pas résolu : un nom public qui désigne une
    /// machine du réseau local n'est pas reconnu.
    pub fn is_local_network(&self) -> bool {
        match self.0.host() {
            Some(Host::Ipv4(ip)) => is_local_ipv4(ip),
            Some(Host::Ipv6(ip)) => is_local_ipv6(ip),
            Some(Host::Domain(name)) => is_local_name(name),
            None => false,
        }
    }
}

/// Suffixes réservés à un usage local : RFC 6761 (`localhost`), RFC 6762 (`local`), RFC 8375
/// (`home.arpa`), ICANN 2024 (`internal`) ; `lan` : usage courant des box et routeurs, sans domaine
/// public.
const LOCAL_SUFFIXES: [&str; 5] = ["localhost", "local", "lan", "home.arpa", "internal"];

fn is_local_name(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    !name.contains('.')
        || LOCAL_SUFFIXES.iter().any(|suffix| {
            name.strip_suffix(suffix)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
}

fn is_local_ipv4(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        // 0.0.0.0/8 : "ce réseau" (0.0.0.0 joint la machine elle-même sous Linux).
        || first == 0
        // 100.64.0.0/10 : espace partagé (CGNAT, réseaux privés virtuels).
        || (first == 100 && (64..128).contains(&second))
}

fn is_local_ipv6(ip: Ipv6Addr) -> bool {
    match ip.to_ipv4_mapped() {
        Some(mapped) => is_local_ipv4(mapped),
        None => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
        }
    }
}

/// Adresse épurée : `schéma://hôte[:port]/chemin`, sans identifiants, paramètres ni fragment. Le
/// chemin est celui de la forme normalisée (sans caractère de contrôle ni retour à la ligne).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactedUrl<'a>(&'a HttpUrl);

impl fmt::Display for RedactedUrl<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let url = self.0.as_url();
        write!(f, "{}://{}", url.scheme(), self.0.host())?;
        if let Some(port) = url.port() {
            write!(f, ":{port}")?;
        }
        f.write_str(url.path())
    }
}

fn check_len(len: usize) -> Result<(), CoreError> {
    if len > HttpUrl::MAX_LEN {
        Err(CoreError::UrlTooLong {
            len,
            max: HttpUrl::MAX_LEN,
        })
    } else {
        Ok(())
    }
}

impl fmt::Display for HttpUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for HttpUrl {
    type Err = CoreError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl AsRef<str> for HttpUrl {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::HttpUrl;
    use crate::CoreError;

    #[test]
    fn new_14_a_redacted_address_keeps_neither_credentials_nor_parameters() {
        let url = HttpUrl::parse("https://moi:motdepasse@cdn.exemple.org:8443/f.iso?jeton=abc#x")
            .unwrap();
        assert_eq!(
            url.redacted().to_string(),
            "https://cdn.exemple.org:8443/f.iso"
        );
        let plain = HttpUrl::parse("http://[::1]/a%20b/c.zip?x=1").unwrap();
        assert_eq!(plain.redacted().to_string(), "http://[::1]/a%20b/c.zip");
        // Port par défaut omis par la forme normalisée.
        let default_port = HttpUrl::parse("https://exemple.org:443/").unwrap();
        assert_eq!(default_port.redacted().to_string(), "https://exemple.org/");
    }

    #[test]
    fn only_plain_http_is_unencrypted() {
        assert!(
            HttpUrl::parse("http://exemple.org/f.zip")
                .unwrap()
                .is_unencrypted()
        );
        assert!(
            HttpUrl::parse("HTTP://exemple.org/f.zip")
                .unwrap()
                .is_unencrypted()
        );
        assert!(
            !HttpUrl::parse("https://exemple.org/f.zip")
                .unwrap()
                .is_unencrypted()
        );
    }

    #[test]
    fn local_network_addresses_are_recognised() {
        for text in [
            "http://localhost/f",
            "http://LOCALHOST./f",
            "http://app.localhost:8080/f",
            "http://nas.local/f",
            "http://box.lan/f",
            "http://routeur/f",
            "http://imprimante.home.arpa/f",
            "http://service.internal/f",
            "http://127.0.0.1/f",
            "http://127.1/f",
            "http://0x7f000001/f",
            "http://10.0.0.8/f",
            "http://172.16.0.1/f",
            "http://172.31.255.255/f",
            "http://192.168.1.1/f",
            "http://169.254.169.254/f",
            "http://100.64.0.1/f",
            "http://100.127.255.254/f",
            "http://0.0.0.0/f",
            "http://[::1]/f",
            "http://[::]/f",
            "http://[fd12:3456::1]/f",
            "http://[fe80::1]/f",
            "http://[::ffff:192.168.1.1]/f",
        ] {
            assert!(HttpUrl::parse(text).unwrap().is_local_network(), "{text}");
        }
        for text in [
            "https://exemple.org/f",
            "https://local.exemple.org/f",
            "https://exemple.local.org/f",
            "https://exemple.planlan/f",
            "https://mylocal.com/f",
            "http://172.32.0.1/f",
            "http://172.15.255.255/f",
            "http://100.128.0.1/f",
            "http://100.63.255.255/f",
            "http://192.169.0.1/f",
            "http://8.8.8.8/f",
            "http://[2001:db8::1]/f",
            "http://[::ffff:8.8.8.8]/f",
        ] {
            assert!(!HttpUrl::parse(text).unwrap().is_local_network(), "{text}");
        }
    }

    #[test]
    fn keeps_the_normalized_form_of_http_and_https_addresses() {
        let url = HttpUrl::parse("HTTPS://Cdimage.Debian.ORG/debian-cd/Debian-13.iso").unwrap();
        assert_eq!(
            url.as_str(),
            "https://cdimage.debian.org/debian-cd/Debian-13.iso"
        );
        assert_eq!(url.host(), "cdimage.debian.org");
        assert_eq!(url.to_string(), url.as_str());
        let as_ref: &str = url.as_ref();
        assert_eq!(as_ref, url.as_str());
        let plain = HttpUrl::parse("http://exemple.org:8080/a?b=c#d").unwrap();
        assert_eq!(plain.as_str(), "http://exemple.org:8080/a?b=c#d");
    }

    #[test]
    fn writes_international_hosts_in_punycode_and_keeps_ipv6_brackets() {
        let url = HttpUrl::parse("https://b\u{fc}cher.example/livre.pdf").unwrap();
        assert_eq!(url.host(), "xn--bcher-kva.example");
        let ipv6 = HttpUrl::parse("http://[::1]:8080/fichier.zip").unwrap();
        assert_eq!(ipv6.host(), "[::1]");
    }

    #[test]
    fn refuses_every_scheme_other_than_http_and_https() {
        for text in [
            "ftp://exemple.org/f.zip",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,<b>x</b>",
            "mailto:contact@exemple.org",
            "magnet:?xt=urn:btih:0000000000000000000000000000000000000000",
            "ws://exemple.org/flux",
        ] {
            assert_eq!(
                HttpUrl::parse(text),
                Err(CoreError::UrlUnsupportedScheme),
                "{text}"
            );
        }
    }

    #[test]
    fn refuses_relative_empty_and_hostless_addresses() {
        for text in [
            "",
            "exemple.org/f.zip",
            "/f.zip",
            "http://",
            "https://:80/f.zip",
        ] {
            assert!(
                matches!(HttpUrl::parse(text), Err(CoreError::UrlUnparsable(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn refuses_control_direction_and_space_characters_anywhere() {
        for text in [
            "https://exemple.org/a\u{0}b",
            "https://exemple.org/a\tb",
            "https://exemple.org/a\nb",
            "https://exemple.org/a\u{7f}b",
            "https://exemple.org/a\u{85}b",
            "https://exemple.org/rapport\u{202e}fdp.exe",
            "https://exemple.org/a\u{2066}b",
            "https://exemple.org/a b",
            "https://exemple.org/a\u{a0}b",
            " https://exemple.org/f.zip",
            "https://exemple.org/f.zip ",
        ] {
            assert_eq!(
                HttpUrl::parse(text),
                Err(CoreError::UrlForbiddenCharacter),
                "{text:?}"
            );
        }
    }

    #[test]
    fn accepts_32_kib_and_refuses_one_byte_more() {
        let prefix = "https://exemple.org/";
        let at_limit = format!("{prefix}{}", "a".repeat(HttpUrl::MAX_LEN - prefix.len()));
        assert_eq!(
            HttpUrl::parse(&at_limit).unwrap().as_str().len(),
            HttpUrl::MAX_LEN
        );
        let over = format!("{at_limit}a");
        assert_eq!(
            HttpUrl::parse(&over),
            Err(CoreError::UrlTooLong {
                len: HttpUrl::MAX_LEN + 1,
                max: HttpUrl::MAX_LEN
            })
        );
    }

    #[test]
    fn refuses_an_address_that_encoding_makes_too_long() {
        // 2 octets reçus par caractère, 6 une fois encodés (%C3%A9).
        let text = format!("https://exemple.org/{}", "\u{e9}".repeat(10_000));
        assert!(text.len() < HttpUrl::MAX_LEN);
        assert!(matches!(
            HttpUrl::parse(&text),
            Err(CoreError::UrlTooLong { .. })
        ));
    }
}
