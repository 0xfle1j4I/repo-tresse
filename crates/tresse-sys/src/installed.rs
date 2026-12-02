//! Navigateurs installés (Réglages > Navigateur) : lesquels sont sur ce poste, comment ouvrir leur
//! page d'extensions, et si l'hôte de Tresse leur est déclaré.
//!
//! Linux : programme cherché dans le `PATH`. Windows : clé `App Paths` du registre (machine, puis
//! utilisateur), où les installateurs déclarent leur programme.

#[cfg(not(windows))]
use std::path::Path;
use std::path::PathBuf;

/// Famille : façon de charger l'extension et format du manifeste de l'hôte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Dossier chargé en mode développeur (`chrome://extensions`).
    Chromium,
    /// Module temporaire (Firefox refuse une extension non signée par Mozilla).
    Firefox,
    /// Fichier `.xpi` (`LibreWolf` permet les extensions non signées).
    LibreWolf,
}

/// Navigateur connu de Tresse.
#[derive(Debug)]
pub struct KnownBrowser {
    /// Identifiant stable.
    pub id: &'static str,
    /// Nom affiché.
    pub name: &'static str,
    /// Famille.
    pub family: Family,
    /// Page de ses extensions, passée au programme au lancement.
    pub extensions_page: &'static str,
    /// Programmes possibles (Linux), dans l'ordre de recherche.
    pub programs: &'static [&'static str],
    /// Dossier des manifestes d'hôtes natifs (Linux) : relatif à `$XDG_CONFIG_HOME` pour la
    /// famille Chromium, au dossier personnel pour Firefox et `LibreWolf`.
    pub hosts_dir: &'static str,
    /// Programme déclaré dans `App Paths` (Windows).
    pub windows_program: Option<&'static str>,
    /// Clé du registre de l'utilisateur qui déclare les hôtes natifs (Windows).
    pub windows_hosts_key: &'static str,
}

/// Navigateurs pris en charge, dans l'ordre d'affichage.
pub const KNOWN: &[KnownBrowser] = &[
    KnownBrowser {
        id: "firefox",
        name: "Firefox",
        family: Family::Firefox,
        extensions_page: "about:debugging#/runtime/this-firefox",
        programs: &["firefox"],
        hosts_dir: ".mozilla/native-messaging-hosts",
        windows_program: Some("firefox.exe"),
        windows_hosts_key: r"Software\Mozilla\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "librewolf",
        name: "LibreWolf",
        family: Family::LibreWolf,
        extensions_page: "about:addons",
        programs: &["librewolf"],
        hosts_dir: ".librewolf/native-messaging-hosts",
        windows_program: Some("librewolf.exe"),
        windows_hosts_key: r"Software\Mozilla\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "chrome",
        name: "Google Chrome",
        family: Family::Chromium,
        extensions_page: "chrome://extensions",
        programs: &["google-chrome-stable", "google-chrome"],
        hosts_dir: "google-chrome/NativeMessagingHosts",
        windows_program: Some("chrome.exe"),
        windows_hosts_key: r"Software\Google\Chrome\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "chromium",
        name: "Chromium",
        family: Family::Chromium,
        extensions_page: "chrome://extensions",
        programs: &["chromium", "chromium-browser"],
        hosts_dir: "chromium/NativeMessagingHosts",
        windows_program: None,
        windows_hosts_key: r"Software\Chromium\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "brave",
        name: "Brave",
        family: Family::Chromium,
        extensions_page: "brave://extensions",
        programs: &["brave-browser", "brave", "brave-browser-stable"],
        hosts_dir: "BraveSoftware/Brave-Browser/NativeMessagingHosts",
        windows_program: Some("brave.exe"),
        windows_hosts_key: r"Software\Google\Chrome\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "edge",
        name: "Microsoft Edge",
        family: Family::Chromium,
        extensions_page: "edge://extensions",
        programs: &["microsoft-edge-stable", "microsoft-edge"],
        hosts_dir: "microsoft-edge/NativeMessagingHosts",
        windows_program: Some("msedge.exe"),
        windows_hosts_key: r"Software\Microsoft\Edge\NativeMessagingHosts",
    },
    KnownBrowser {
        id: "vivaldi",
        name: "Vivaldi",
        family: Family::Chromium,
        extensions_page: "vivaldi://extensions",
        programs: &["vivaldi-stable", "vivaldi"],
        hosts_dir: "vivaldi/NativeMessagingHosts",
        windows_program: Some("vivaldi.exe"),
        windows_hosts_key: r"Software\Google\Chrome\NativeMessagingHosts",
    },
];

/// Navigateur connu par son identifiant.
pub fn known(id: &str) -> Option<&'static KnownBrowser> {
    KNOWN.iter().find(|browser| browser.id == id)
}

/// Navigateurs installés, avec leur programme.
pub fn installed() -> Vec<(&'static KnownBrowser, PathBuf)> {
    KNOWN
        .iter()
        .filter_map(|browser| program(browser).map(|path| (browser, path)))
        .collect()
}

/// Programme du navigateur, s'il est installé.
#[cfg(not(windows))]
pub fn program(browser: &KnownBrowser) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    find_in(browser.programs, &dirs)
}

/// Premier programme exécutable trouvé, dans l'ordre des noms puis des dossiers.
#[cfg(not(windows))]
fn find_in(names: &[&str], dirs: &[PathBuf]) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;
    names.iter().find_map(|name| {
        dirs.iter()
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(name))
            .find(|candidate| {
                std::fs::metadata(candidate)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })
    })
}

/// Programme du navigateur, s'il est installé (clé `App Paths`).
#[cfg(windows)]
pub fn program(browser: &KnownBrowser) -> Option<PathBuf> {
    let name = browser.windows_program?;
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}");
    [
        windows_registry::LOCAL_MACHINE,
        windows_registry::CURRENT_USER,
    ]
    .iter()
    .find_map(|root| root.open(&key).ok()?.get_string("").ok())
    .map(|path| PathBuf::from(path.trim_matches('"')))
    .filter(|path| path.is_file())
}

/// Dossier où ce navigateur cherche le manifeste de l'hôte (Linux).
#[cfg(not(windows))]
pub fn hosts_dir(browser: &KnownBrowser, config_home: &Path, home: &Path) -> PathBuf {
    match browser.family {
        Family::Chromium => config_home.join(browser.hosts_dir),
        Family::Firefox | Family::LibreWolf => home.join(browser.hosts_dir),
    }
}

/// Déclare l'hôte à ce navigateur, même s'il n'a encore jamais été lancé (Linux) ; les autres
/// navigateurs l'ont à chaque démarrage de Tresse (`browsers::register`).
#[cfg(not(windows))]
pub fn declare_host(
    browser: &KnownBrowser,
    manifest: &crate::browsers::HostManifest<'_>,
    config_home: &Path,
    home: &Path,
) -> std::io::Result<()> {
    let content = match browser.family {
        Family::Chromium => manifest.to_json(),
        Family::Firefox | Family::LibreWolf => manifest.to_gecko_json(),
    };
    let target = hosts_dir(browser, config_home, home).join(format!("{}.json", manifest.name));
    crate::browsers::write_atomically(&target, &content)
}

/// L'hôte `name` est-il déclaré à ce navigateur ?
#[cfg(not(windows))]
pub fn host_declared(browser: &KnownBrowser, name: &str, config_home: &Path, home: &Path) -> bool {
    hosts_dir(browser, config_home, home)
        .join(format!("{name}.json"))
        .is_file()
}

/// L'hôte `name` est-il déclaré à ce navigateur ? (clé du registre de l'utilisateur)
#[cfg(windows)]
pub fn host_declared(browser: &KnownBrowser, name: &str) -> bool {
    windows_registry::CURRENT_USER
        .open(format!(r"{}\{name}", browser.windows_hosts_key))
        .is_ok()
}

#[cfg(test)]
#[cfg(not(windows))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::{Family, KNOWN, find_in, host_declared, known};

    #[test]
    fn a_browser_program_is_found_only_if_executable() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let dirs = vec![first.path().to_path_buf(), second.path().to_path_buf()];
        // Présent mais pas exécutable : ignoré.
        std::fs::write(first.path().join("chromium"), "").unwrap();
        assert_eq!(find_in(&["chromium", "chromium-browser"], &dirs), None);
        let program = second.path().join("chromium-browser");
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            find_in(&["chromium", "chromium-browser"], &dirs),
            Some(program)
        );
    }

    #[test]
    fn each_family_has_its_hosts_folder_and_extensions_page() {
        let config = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let brave = known("brave").unwrap();
        assert_eq!(brave.family, Family::Chromium);
        assert_eq!(brave.extensions_page, "brave://extensions");
        assert!(!host_declared(
            brave,
            "app.tresse.hote",
            config.path(),
            home.path()
        ));
        let dir = config
            .path()
            .join("BraveSoftware/Brave-Browser/NativeMessagingHosts");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.tresse.hote.json"), "{}").unwrap();
        assert!(host_declared(
            brave,
            "app.tresse.hote",
            config.path(),
            home.path()
        ));
        let firefox = known("firefox").unwrap();
        let dir = home.path().join(".mozilla/native-messaging-hosts");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.tresse.hote.json"), "{}").unwrap();
        assert!(host_declared(
            firefox,
            "app.tresse.hote",
            config.path(),
            home.path()
        ));
        // Identifiants uniques.
        for browser in KNOWN {
            assert_eq!(
                KNOWN.iter().filter(|other| other.id == browser.id).count(),
                1
            );
        }
    }
}
