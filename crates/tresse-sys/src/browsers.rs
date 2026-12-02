//! Enregistrement de l'hôte de messagerie native auprès des navigateurs (T4.4), refait à chaque
//! démarrage de l'application : elle a pu être déplacée ou mise à jour.
//!
//! Linux : un manifeste par navigateur présent, dans son dossier `NativeMessagingHosts` (famille
//! Chromium) ou `native-messaging-hosts` (Firefox, `LibreWolf`).
//! Windows : un manifeste par famille dans le dossier de données, désigné par une clé HKCU par
//! navigateur. Seule l'extension de Tresse peut parler à l'hôte (`allowed_origins` pour Chromium,
//! `allowed_extensions` pour Firefox).

use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

/// Ce que le navigateur doit savoir de l'hôte.
#[derive(Debug, Clone)]
pub struct HostManifest<'a> {
    /// Nom de l'hôte (`app.tresse.hote`).
    pub name: &'a str,
    /// Description.
    pub description: &'a str,
    /// Programme de l'hôte (chemin absolu).
    pub program: &'a Path,
    /// Identifiants des extensions autorisées (Chromium).
    pub extensions: &'a [&'a str],
    /// Identifiants des extensions autorisées (Firefox, `LibreWolf`).
    pub gecko_extensions: &'a [&'a str],
}

impl HostManifest<'_> {
    /// Manifeste JSON (format Chrome, Edge, Brave, Vivaldi, Chromium).
    pub fn to_json(&self) -> String {
        let origins: Vec<String> = self
            .extensions
            .iter()
            .map(|id| format!("chrome-extension://{id}/"))
            .collect();
        let manifest = serde_json::json!({
            "name": self.name,
            "description": self.description,
            "path": self.program.to_string_lossy(),
            "type": "stdio",
            "allowed_origins": origins,
        });
        serde_json::to_string_pretty(&manifest).unwrap_or_default()
    }

    /// Manifeste JSON au format Firefox (Firefox, `LibreWolf`).
    pub fn to_gecko_json(&self) -> String {
        let manifest = serde_json::json!({
            "name": self.name,
            "description": self.description,
            "path": self.program.to_string_lossy(),
            "type": "stdio",
            "allowed_extensions": self.gecko_extensions,
        });
        serde_json::to_string_pretty(&manifest).unwrap_or_default()
    }
}

/// Résultat d'un enregistrement : ce qui a été écrit, ce qui a échoué (chemin ou clé).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Registration {
    /// Manifestes ou clés écrits.
    pub written: Vec<String>,
    /// Échecs (droits, disque).
    pub failed: Vec<String>,
}

/// Dossiers de configuration des navigateurs (Linux), relatifs à `$XDG_CONFIG_HOME`.
#[cfg(not(windows))]
const BROWSERS: &[&str] = &[
    "google-chrome",
    "google-chrome-beta",
    "google-chrome-unstable",
    "chromium",
    "BraveSoftware/Brave-Browser",
    "microsoft-edge",
    "microsoft-edge-beta",
    "vivaldi",
];

/// Dossiers des manifestes de la famille Firefox (Linux), mesurés le 2026-12-01 : `LibreWolf` 158
/// (`Services.dirsvc`) lit `~/.librewolf/native-messaging-hosts` et `~/.mozilla/native-messaging-hosts`,
/// Firefox 160 (`strace`) `~/.mozilla/native-messaging-hosts`, même quand leurs profils sont en XDG
/// (`~/.config/librewolf`, `~/.config/mozilla`) : jamais les dossiers XDG. Créer ces dossiers ne
/// déplace pas leurs profils (vérifié pour les deux).
#[cfg(not(windows))]
fn gecko_targets(config_home: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let Some(home) = home else {
        return Vec::new();
    };
    let mut targets = Vec::new();
    if home.join(".librewolf").is_dir() || config_home.join("librewolf").is_dir() {
        targets.push(home.join(".librewolf/native-messaging-hosts"));
    }
    if home.join(".mozilla").is_dir() || config_home.join("mozilla").is_dir() {
        targets.push(home.join(".mozilla/native-messaging-hosts"));
    }
    targets
}

/// Dossier personnel (Linux), pour les emplacements historiques de Firefox.
#[cfg(not(windows))]
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
}

/// Dossier de configuration de l'utilisateur (Linux) : `$XDG_CONFIG_HOME`, sinon `~/.config`.
#[cfg(not(windows))]
pub fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute())
                .map(|home| home.join(".config"))
        })
}

/// Écrit le manifeste pour chaque navigateur installé (son dossier de configuration existe) ;
/// rien pour les autres, ils l'auront au prochain démarrage de Tresse.
#[cfg(not(windows))]
pub fn register(
    manifest: &HostManifest<'_>,
    config_home: &Path,
    home: Option<&Path>,
) -> Registration {
    let mut done = Registration::default();
    let gecko = manifest.to_gecko_json();
    for hosts in gecko_targets(config_home, home) {
        let target = hosts.join(format!("{}.json", manifest.name));
        let label = target.to_string_lossy().into_owned();
        match write_atomically(&target, &gecko) {
            Ok(()) => done.written.push(label),
            Err(_) => done.failed.push(label),
        }
    }
    let content = manifest.to_json();
    for browser in BROWSERS {
        let profile = config_home.join(browser);
        if !profile.is_dir() {
            continue;
        }
        let target = profile
            .join("NativeMessagingHosts")
            .join(format!("{}.json", manifest.name));
        let label = target.to_string_lossy().into_owned();
        match write_atomically(&target, &content) {
            Ok(()) => done.written.push(label),
            Err(_) => done.failed.push(label),
        }
    }
    done
}

/// Retire les manifestes (désinstallation).
#[cfg(not(windows))]
pub fn unregister(name: &str, config_home: &Path, home: Option<&Path>) -> Registration {
    let mut done = Registration::default();
    let chromium = BROWSERS
        .iter()
        .map(|browser| config_home.join(browser).join("NativeMessagingHosts"));
    for hosts in chromium.chain(gecko_targets(config_home, home)) {
        let target = hosts.join(format!("{name}.json"));
        let label = target.to_string_lossy().into_owned();
        match std::fs::remove_file(&target) {
            Ok(()) => done.written.push(label),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => done.failed.push(label),
        }
    }
    done
}

/// Clés des navigateurs (Windows, HKCU) ; Brave et Vivaldi lisent celle de Chrome.
#[cfg(windows)]
const KEYS: &[&str] = &[
    r"Software\Google\Chrome\NativeMessagingHosts",
    r"Software\Microsoft\Edge\NativeMessagingHosts",
    r"Software\Chromium\NativeMessagingHosts",
];
/// Clé de la famille Firefox (Windows, HKCU) : Firefox et `LibreWolf` lisent tous deux celle de
/// Mozilla (`NativeManifests.sys.mjs`).
#[cfg(windows)]
const GECKO_KEYS: &[&str] = &[r"Software\Mozilla\NativeMessagingHosts"];

/// Écrit le manifeste dans `data_dir` et le désigne dans les clés HKCU des navigateurs.
#[cfg(windows)]
pub fn register(manifest: &HostManifest<'_>, data_dir: &Path) -> Registration {
    let mut done = Registration::default();
    let file = data_dir.join(format!("{}.json", manifest.name));
    if write_atomically(&file, &manifest.to_json()).is_err() {
        done.failed.push(file.to_string_lossy().into_owned());
        return done;
    }
    let gecko_file = data_dir.join(format!("{}.firefox.json", manifest.name));
    if write_atomically(&gecko_file, &manifest.to_gecko_json()).is_err() {
        done.failed.push(gecko_file.to_string_lossy().into_owned());
        return done;
    }
    let chromium = KEYS.iter().map(|key| (key, file.to_string_lossy()));
    let gecko = GECKO_KEYS
        .iter()
        .map(|key| (key, gecko_file.to_string_lossy()));
    for (key, value) in chromium.chain(gecko) {
        let path = format!(r"{key}\{}", manifest.name);
        let result = windows_registry::CURRENT_USER
            .create(&path)
            .and_then(|created| created.set_string("", &*value));
        match result {
            Ok(()) => done.written.push(path),
            Err(_) => done.failed.push(path),
        }
    }
    done
}

/// Retire les clés et le manifeste (désinstallation).
#[cfg(windows)]
pub fn unregister(name: &str, data_dir: &Path) -> Registration {
    let mut done = Registration::default();
    for key in KEYS.iter().chain(GECKO_KEYS) {
        let path = format!(r"{key}\{name}");
        match windows_registry::CURRENT_USER.remove_tree(&path) {
            Ok(()) => done.written.push(path),
            Err(_) => done.failed.push(path),
        }
    }
    let _ = std::fs::remove_file(data_dir.join(format!("{name}.json")));
    let _ = std::fs::remove_file(data_dir.join(format!("{name}.firefox.json")));
    done
}

/// Écrit dans un fichier voisin puis renomme : un navigateur ne lit jamais un manifeste à moitié
/// écrit.
pub(crate) fn write_atomically(target: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temporary = target.with_file_name(name);
    std::fs::write(&temporary, content)?;
    std::fs::rename(&temporary, target)
}

#[cfg(test)]
#[cfg(not(windows))]
mod tests {
    use std::path::Path;

    use super::{HostManifest, register, unregister};

    fn manifest(program: &Path) -> HostManifest<'_> {
        HostManifest {
            name: "app.tresse.hote",
            description: "Tresse",
            program,
            extensions: &["aaimkiidhabefibammcagilkccnncpbb"],
            gecko_extensions: &["tresse@app.tresse"],
        }
    }

    #[test]
    fn the_host_is_registered_for_installed_browsers_only() {
        let config = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(config.path().join("chromium")).unwrap();
        std::fs::create_dir_all(config.path().join("BraveSoftware/Brave-Browser")).unwrap();
        let program = Path::new("/opt/tresse/tresse-host");
        let done = register(&manifest(program), config.path(), None);
        assert_eq!(done.written.len(), 2, "{done:?}");
        assert_eq!(done.failed, Vec::<String>::new());
        let written = config
            .path()
            .join("chromium/NativeMessagingHosts/app.tresse.hote.json");
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&written).unwrap()).unwrap();
        assert_eq!(json["path"], "/opt/tresse/tresse-host");
        assert_eq!(json["type"], "stdio");
        assert_eq!(
            json["allowed_origins"][0],
            "chrome-extension://aaimkiidhabefibammcagilkccnncpbb/"
        );
        // Navigateur absent : aucun dossier créé pour lui.
        assert!(!config.path().join("google-chrome").exists());
        // Désinstallation : les deux manifestes partent, rien d'autre.
        let removed = unregister("app.tresse.hote", config.path(), None);
        assert_eq!(removed.written.len(), 2);
        assert!(!written.exists());
        assert!(config.path().join("chromium").is_dir());
    }

    #[test]
    fn firefox_and_librewolf_get_a_manifest_in_their_own_format() {
        let config = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        // LibreWolf en XDG (profils dans ~/.config) : manifeste dans ~/.librewolf, seul lu.
        std::fs::create_dir_all(config.path().join("librewolf/librewolf")).unwrap();
        let program = Path::new("/opt/tresse/tresse-host");
        let done = register(&manifest(program), config.path(), Some(home.path()));
        assert_eq!(done.written.len(), 1, "{done:?}");
        let hosts = home.path().join(".librewolf/native-messaging-hosts");
        let json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(hosts.join("app.tresse.hote.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(json["path"], "/opt/tresse/tresse-host");
        assert_eq!(json["allowed_extensions"][0], "tresse@app.tresse");
        assert!(json.get("allowed_origins").is_none());
        assert!(!home.path().join(".mozilla").exists());
        assert!(
            !config
                .path()
                .join("librewolf/native-messaging-hosts")
                .exists()
        );
        // Firefox aux profils en XDG : il lit quand même ~/.mozilla/native-messaging-hosts.
        std::fs::create_dir_all(config.path().join("mozilla/firefox")).unwrap();
        let done = register(&manifest(program), config.path(), Some(home.path()));
        assert_eq!(done.written.len(), 2, "{done:?}");
        let removed = unregister("app.tresse.hote", config.path(), Some(home.path()));
        assert_eq!(removed.written.len(), 2);
    }
}
