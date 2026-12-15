//! Nouvelles versions (NEW-29) : la liste des versions publiées du dépôt public est lue une fois
//! par jour au plus (réglage `checkUpdates`), et une version plus récente est annoncée
//! (`updateAvailable`, une fois par version et par session). Rien n'est téléchargé ni installé :
//! l'interface ouvre la page de la version (`openUpdatePage`).
//!
//! Seules les étiquettes `vX.Y.Z` et `vX.Y.Z-beta.N` comptent ; une version de test n'est proposée
//! qu'avec le réglage `testVersions`. L'adresse de la page est reconstruite depuis l'étiquette
//! validée : rien de la réponse n'est ouvert tel quel.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use tokio::time::Instant;
use tresse_api::{self as api, ApiError, BackendEvent, ErrorCode};
use tresse_core::HttpUrl;
use tresse_engine::EngineError;

use super::runner::Runner;
use super::{Internal, Queue, answer};
use crate::handle::Reply;

/// Versions publiées du dépôt public (API de GitHub), les plus récentes d'abord.
const FEED: &str = "https://api.github.com/repos/0xfle1j4I/repo-tresse/releases?per_page=30";
/// Page d'une version, suivie de l'étiquette.
const RELEASE_PAGE: &str = "https://github.com/0xfle1j4I/repo-tresse/releases/tag/";
/// Réponse lue au plus (30 versions avec leurs notes : quelques dizaines de Kio).
const MAX_FEED_BYTES: usize = 2 * 1024 * 1024;
/// Interrogation abandonnée au-delà.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// Entre deux vérifications automatiques.
const EVERY: SignedDuration = SignedDuration::from_hours(24);
/// Première vérification après le démarrage : l'application s'ouvre d'abord.
const FIRST_DELAY: Duration = Duration::from_mins(1);
/// Après un échec (hors ligne...).
const RETRY: Duration = Duration::from_hours(1);
/// Clés de `meta` : dernière vérification réussie (RFC 3339) et plus récente version vue.
const META_CHECKED: &str = "updateCheckedAt";
const META_LATEST: &str = "updateLatest";

/// Numéro de version publié, ordonné : `X.Y.Z-beta.N` passe avant `X.Y.Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Release {
    major: u64,
    minor: u64,
    patch: u64,
    stage: Stage,
}

/// L'ordre des variantes est l'ordre des versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Beta(u64),
    Stable,
}

impl Release {
    /// `X.Y.Z` ou `X.Y.Z-beta.N`, avec ou sans `v` devant ; rien d'autre.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (core, stage) = match text.split_once('-') {
            Some((core, pre)) => (core, Stage::Beta(number(pre.strip_prefix("beta.")?)?)),
            None => (text, Stage::Stable),
        };
        if stage == Stage::Beta(0) {
            return None;
        }
        let mut parts = core.split('.');
        let release = Self {
            major: number(parts.next()?)?,
            minor: number(parts.next()?)?,
            patch: number(parts.next()?)?,
            stage,
        };
        parts.next().is_none().then_some(release)
    }

    /// Version de test.
    pub(crate) const fn is_test(self) -> bool {
        matches!(self.stage, Stage::Beta(_))
    }

    /// Page de la version sur le dépôt public.
    pub(crate) fn page(self) -> String {
        format!("{RELEASE_PAGE}v{self}")
    }

    fn to_api(self) -> api::AvailableUpdate {
        api::AvailableUpdate {
            version: self.to_string(),
            test: self.is_test(),
        }
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.stage {
            Stage::Beta(n) => write!(f, "-beta.{n}"),
            Stage::Stable => Ok(()),
        }
    }
}

fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let canonical = text == "0" || !text.starts_with('0');
    if digits && canonical {
        text.parse().ok()
    } else {
        None
    }
}

/// Version de cette application.
pub(crate) fn current() -> Option<Release> {
    Release::parse(env!("CARGO_PKG_VERSION"))
}

/// Page à ouvrir pour une version annoncée (`openUpdatePage`) ; `None` si le texte n'est pas une
/// version.
pub fn release_page(version: &str) -> Option<String> {
    Release::parse(version).map(Release::page)
}

/// Réponse qui n'est pas une liste de versions (page d'erreur, limite de l'API...).
#[derive(Debug, PartialEq, Eq)]
struct Unreadable;

/// Plus récente version de la liste (aucune si la liste est vide) : brouillons exclus, versions de
/// test seulement si `include_tests`, publication ignorée si son drapeau `prerelease` contredit son
/// étiquette.
fn newest(body: &[u8], include_tests: bool) -> Result<Option<Release>, Unreadable> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Unreadable)?;
    let entries = value.as_array().ok_or(Unreadable)?;
    Ok(entries
        .iter()
        .filter(|entry| !flag(entry, "draft"))
        .filter_map(|entry| {
            let release = Release::parse(entry.get("tag_name")?.as_str()?)?;
            let coherent = flag(entry, "prerelease") == release.is_test();
            (coherent && (include_tests || !release.is_test())).then_some(release)
        })
        .max())
}

fn flag(entry: &Value, key: &str) -> bool {
    entry.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// État des vérifications, dans l'acteur.
#[derive(Debug, Default)]
pub(super) struct Updates {
    /// Dernière vérification réussie.
    checked_at: Option<Timestamp>,
    /// Plus récente version vue (gardée entre deux sessions).
    latest: Option<Release>,
    /// Déjà annoncée par `updateAvailable` dans cette session.
    announced: Option<Release>,
    /// Prochaine vérification automatique (aucune si le réglage est coupé).
    next: Option<Instant>,
    /// Interrogation en cours.
    running: bool,
    /// Demandes `checkUpdate { now }` qui attendent la réponse.
    waiting: Vec<Reply<api::UpdateStatus>>,
}

impl Updates {
    pub(super) const fn due(&self) -> Option<Instant> {
        if self.running { None } else { self.next }
    }
}

impl<R: Runner> Queue<R> {
    /// Relit la dernière vérification (premier tour de l'acteur) et prévoit la suivante.
    pub(super) async fn load_updates(&mut self) {
        let checked = self.handle.meta(META_CHECKED).await.ok().flatten();
        let latest = self.handle.meta(META_LATEST).await.ok().flatten();
        self.updates.checked_at = checked.and_then(|text| text.parse().ok());
        self.updates.latest = latest.as_deref().and_then(Release::parse);
        self.plan_updates();
    }

    /// Prochaine vérification automatique : 24 h après la dernière réussie, jamais avant une
    /// minute après le démarrage ; aucune si le réglage est coupé.
    pub(super) fn plan_updates(&mut self) {
        self.updates.next = self.settings.check_updates.then(|| {
            let since = self
                .updates
                .checked_at
                .map(|at| at.duration_until(Timestamp::now()));
            let wait = since
                .and_then(|elapsed| Duration::try_from(EVERY.checked_sub(elapsed)?).ok())
                .unwrap_or_default();
            Instant::now() + wait.max(FIRST_DELAY)
        });
    }

    /// Réglages changés : versions de test prises ou retirées, vérification coupée ou rétablie.
    pub(super) fn on_update_settings(&mut self, before: (bool, bool)) {
        let now = (self.settings.check_updates, self.settings.test_versions);
        if now == before {
            return;
        }
        if now.1 != before.1 {
            // L'autre canal : la dernière vérification ne dit rien de lui.
            self.updates.checked_at = None;
        }
        self.plan_updates();
    }

    /// `checkUpdate` : maintenant (`now`), ou le dernier résultat connu.
    pub(super) fn check_update(
        &mut self,
        request: &api::CheckUpdateRequest,
        reply: Reply<api::UpdateStatus>,
    ) {
        if request.now {
            self.updates.waiting.push(reply);
            self.fetch_releases();
        } else {
            answer(reply, Ok(self.update_status()));
        }
    }

    /// Échéance de la vérification automatique.
    pub(super) fn on_update_due(&mut self) {
        self.updates.next = None;
        self.fetch_releases();
    }

    /// Lance l'interrogation (une seule à la fois) ; la réponse revient par `Internal`.
    fn fetch_releases(&mut self) {
        if self.updates.running {
            return;
        }
        let Ok(url) = HttpUrl::parse(FEED) else {
            tracing::error!("adresse de la liste des versions invalide");
            return;
        };
        self.updates.running = true;
        let fetch = self.runner.fetch_document(url, MAX_FEED_BYTES);
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let result = match tokio::time::timeout(FETCH_TIMEOUT, fetch).await {
                Ok(result) => result,
                Err(_) => Err(EngineError::Stalled),
            };
            // Acteur arrêté : plus personne à prévenir.
            let _ = internal.send(Internal::Releases(result));
        });
    }

    /// Réponse de la liste des versions.
    pub(super) async fn on_releases(&mut self, result: Result<Vec<u8>, EngineError>) {
        self.updates.running = false;
        let found = result
            .map_err(|error| tracing::warn!(erreur = %error, "versions publiées injoignables"))
            .ok()
            .and_then(|body| {
                newest(&body, self.settings.test_versions)
                    .map_err(|Unreadable| tracing::warn!("liste des versions publiées illisible"))
                    .ok()
            });
        let waiting = std::mem::take(&mut self.updates.waiting);
        let Some(latest) = found else {
            if self.settings.check_updates {
                self.updates.next = Some(Instant::now() + RETRY);
            }
            for reply in waiting {
                answer(
                    reply,
                    Err(ApiError::new(
                        ErrorCode::Unavailable,
                        "Impossible de joindre la liste des versions de Tresse : vérifiez la \
                         connexion, puis réessayez.",
                    )),
                );
            }
            return;
        };
        let now = Timestamp::now();
        self.updates.checked_at = Some(now);
        self.updates.latest = latest;
        let latest_text = latest
            .map(|release| release.to_string())
            .unwrap_or_default();
        for (key, value) in [(META_CHECKED, now.to_string()), (META_LATEST, latest_text)] {
            if let Err(error) = self.handle.set_meta(key, &value).await {
                tracing::warn!(erreur = %error, "vérification des versions non enregistrée");
            }
        }
        self.plan_updates();
        if let Some(available) = self.available()
            && self.updates.announced != Some(available)
        {
            self.updates.announced = Some(available);
            tracing::info!(version = %available, "nouvelle version publiée");
            self.emit(BackendEvent::UpdateAvailable {
                update: available.to_api(),
            });
        }
        let status = self.update_status();
        for reply in waiting {
            answer(reply, Ok(status.clone()));
        }
    }

    /// Version plus récente que celle-ci, selon le canal choisi.
    fn available(&self) -> Option<Release> {
        let latest = self.updates.latest?;
        let wanted = self.settings.test_versions || !latest.is_test();
        (wanted && current().is_some_and(|current| latest > current)).then_some(latest)
    }

    fn update_status(&self) -> api::UpdateStatus {
        api::UpdateStatus {
            current: env!("CARGO_PKG_VERSION").to_owned(),
            checked_at: self.updates.checked_at.map(|at| at.to_string()),
            available: self.available().map(Release::to_api),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Release, Unreadable, newest, release_page};

    fn r(text: &str) -> Release {
        Release::parse(text).unwrap()
    }

    #[test]
    fn new_29_versions_parse_and_order_with_tests_before_their_stable() {
        assert!(r("v0.1.1") < r("0.2.0-beta.1"));
        assert!(r("0.2.0-beta.1") < r("0.2.0-beta.2"));
        assert!(r("0.2.0-beta.9") < r("0.2.0"));
        assert!(r("0.2.0") < r("0.10.0"));
        assert_eq!(r("v1.2.3-beta.4").to_string(), "1.2.3-beta.4");
        for bad in [
            "",
            "v",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-rc.1",
            "1.2.3-beta.0",
            "1.2.3-beta.01",
            "vv1.2.3",
            "1.2.3 ",
            "1.2.x",
        ] {
            assert_eq!(Release::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn new_29_the_newest_release_is_taken_from_the_feed() {
        let feed = br#"[
            {"tag_name": "v0.3.0-beta.1", "prerelease": true, "draft": false},
            {"tag_name": "v0.9.0", "prerelease": false, "draft": true},
            {"tag_name": "v0.2.1", "prerelease": false, "draft": false},
            {"tag_name": "v0.2.2", "prerelease": true, "draft": false},
            {"tag_name": "v0.4.0-beta.1", "prerelease": false, "draft": false},
            {"tag_name": "nightly", "prerelease": false},
            {"name": "sans etiquette"},
            {"tag_name": "v0.2.0"}
        ]"#;
        assert_eq!(newest(feed, false), Ok(Some(r("0.2.1"))));
        assert_eq!(newest(feed, true), Ok(Some(r("0.3.0-beta.1"))));
        assert_eq!(newest(b"[]", false), Ok(None));
        assert_eq!(
            newest(b"{\"message\": \"rate limit\"}", false),
            Err(Unreadable)
        );
        assert_eq!(newest(b"<html>", false), Err(Unreadable));
    }

    #[test]
    fn new_29_the_page_is_rebuilt_from_a_valid_version_only() {
        assert_eq!(
            release_page("0.2.0-beta.1").as_deref(),
            Some("https://github.com/0xfle1j4I/repo-tresse/releases/tag/v0.2.0-beta.1")
        );
        assert_eq!(release_page("0.2.0/../../evil"), None);
        assert_eq!(release_page("javascript:alert(1)"), None);
    }
}
