//! Réglages > Navigateur : navigateurs installés et aide à l'ajout de l'extension, comme la page
//! "Intégration aux navigateurs" d'IDM. Sans extension publiée dans les boutiques, Tresse ne peut
//! pas l'installer lui-même : il ouvre la page d'extensions du navigateur, donne le chemin du
//! dossier ou du fichier à y choisir (copié, à coller dans le sélecteur du navigateur) et déclare
//! son hôte à ce navigateur. Le gestionnaire de fichiers n'est pas ouvert : il ne sert à rien
//! pour charger l'extension et cache la fenêtre du navigateur.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use tresse_api::{
    ApiError, BrowserFamily, ErrorCode, ExtensionSetup, ExtensionSetupRequest, InstalledBrowser,
};
use tresse_sys::browsers::HostManifest;
use tresse_sys::installed::{self, Family};

/// Hôte de messagerie native installé à côté de l'application.
pub fn host_program() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "tresse-host.exe"
    } else {
        "tresse-host"
    };
    std::env::current_exe()
        .ok()
        .map(|program| program.with_file_name(name))
        .filter(|host| host.is_file())
}

/// Manifeste de l'hôte pour ce programme.
pub fn manifest(host: &Path) -> HostManifest<'_> {
    HostManifest {
        name: tresse_ipc::HOST_NAME,
        description: "Tresse : téléchargements confiés par le navigateur",
        program: host,
        extensions: &[tresse_ipc::EXTENSION_ID],
        gecko_extensions: &[tresse_ipc::GECKO_EXTENSION_ID],
    }
}

const fn family_to_api(family: Family) -> BrowserFamily {
    match family {
        Family::Chromium => BrowserFamily::Chromium,
        Family::Firefox => BrowserFamily::Firefox,
        Family::LibreWolf => BrowserFamily::LibreWolf,
    }
}

#[cfg(not(windows))]
fn declared(browser: &installed::KnownBrowser) -> bool {
    match (
        tresse_sys::browsers::config_home(),
        tresse_sys::browsers::home_dir(),
    ) {
        (Some(config), Some(home)) => {
            installed::host_declared(browser, tresse_ipc::HOST_NAME, &config, &home)
        }
        _ => false,
    }
}

#[cfg(windows)]
fn declared(browser: &installed::KnownBrowser) -> bool {
    installed::host_declared(browser, tresse_ipc::HOST_NAME)
}

/// `listBrowsers` : navigateurs installés sur ce poste.
#[tauri::command]
pub async fn list_browsers() -> Result<Vec<InstalledBrowser>, ApiError> {
    tauri::async_runtime::spawn_blocking(|| {
        installed::installed()
            .into_iter()
            .map(|(browser, _)| InstalledBrowser {
                id: browser.id.to_owned(),
                name: browser.name.to_owned(),
                family: family_to_api(browser.family),
                extensions_page: browser.extensions_page.to_owned(),
                host_declared: declared(browser),
            })
            .collect()
    })
    .await
    .map_err(|_| ApiError::new(ErrorCode::Internal, "Recherche des navigateurs impossible."))
}

/// Fichiers de l'extension livrés avec l'application.
struct Package {
    /// Dossier pour la famille Chromium (chargé en mode développeur).
    chromium: PathBuf,
    /// Dossier pour Firefox (module temporaire : son `manifest.json`).
    firefox: PathBuf,
    /// Paquet pour `LibreWolf`.
    xpi: PathBuf,
}

impl Package {
    /// Disposition installée : `chromium/`, `firefox/`, `tresse-firefox.xpi`.
    fn installed(dir: &Path) -> Self {
        Self {
            chromium: dir.join("chromium"),
            firefox: dir.join("firefox"),
            xpi: dir.join("tresse-firefox.xpi"),
        }
    }

    fn exists(&self) -> bool {
        self.chromium.join("manifest.json").is_file()
    }
}

/// Extension livrée : `TRESSE_EXTENSION_DIR`, puis `<préfixe>/share/tresse-desktop/extension`
/// (installation depuis les sources ou paquets), puis les ressources de l'application, puis le
/// dépôt (développement : `extension/dist`).
fn package(app: &AppHandle) -> Option<Package> {
    let mut candidates: Vec<Package> = Vec::new();
    if let Some(dir) = std::env::var_os("TRESSE_EXTENSION_DIR").map(PathBuf::from) {
        candidates.push(Package::installed(&dir));
    }
    if let Some(prefix) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(Path::to_path_buf))
    {
        candidates.push(Package::installed(
            &prefix.join("share/tresse-desktop/extension"),
        ));
    }
    if let Ok(resources) = app.path().resource_dir() {
        candidates.push(Package::installed(&resources.join("extension")));
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../extension");
    candidates.push(Package {
        chromium: repo.join("dist"),
        firefox: repo.join("dist-firefox"),
        xpi: repo.join("tresse-firefox.xpi"),
    });
    candidates.into_iter().find(Package::exists)
}

/// `setupExtension` : ouvre la page d'extensions du navigateur, donne le chemin de l'extension et
/// déclare l'hôte de Tresse à ce navigateur.
#[tauri::command]
pub async fn setup_extension(
    app: AppHandle,
    request: ExtensionSetupRequest,
) -> Result<ExtensionSetup, ApiError> {
    let browser = installed::known(&request.browser)
        .ok_or_else(|| ApiError::invalid("browser", "Navigateur inconnu."))?;
    let program = installed::program(browser).ok_or_else(|| {
        ApiError::new(
            ErrorCode::NotFound,
            format!("{} n'est pas installé sur ce poste.", browser.name),
        )
    })?;
    // Déclaration de l'hôte pour ce navigateur, même s'il n'a jamais été lancé (Linux) ; sous
    // Windows, les clés sont écrites à chaque démarrage.
    #[cfg(not(windows))]
    if let (Some(host), Some(config), Some(home)) = (
        host_program(),
        tresse_sys::browsers::config_home(),
        tresse_sys::browsers::home_dir(),
    ) && installed::declare_host(browser, &manifest(&host), &config, &home).is_err()
    {
        tracing::warn!(navigateur = browser.id, "hôte non déclaré au navigateur");
    }
    // Programme désigné par son chemin, page fixe : aucune donnée de l'utilisateur. La famille
    // Chromium refuse les adresses `chrome://` venues de la ligne de commande (onglet vide,
    // constaté sur Chromium 1xx et Brave) : le navigateur est seulement lancé, l'adresse est collée
    // par l'utilisateur (l'interface la copie).
    let page_opened = browser.family != Family::Chromium;
    let mut command = std::process::Command::new(&program);
    if page_opened {
        command.arg(browser.extensions_page);
    }
    let mut child = command.spawn().map_err(|_| {
        ApiError::new(
            ErrorCode::Internal,
            format!("Impossible de lancer {}.", browser.name),
        )
    })?;
    std::thread::spawn(move || {
        // Le navigateur vit sa vie ; on le récupère seulement à sa fin (pas de processus zombie).
        let _ = child.wait();
    });
    let package = package(&app).map(|package| match browser.family {
        Family::Chromium => package.chromium,
        Family::Firefox => package.firefox.join("manifest.json"),
        Family::LibreWolf => package.xpi,
    });
    Ok(ExtensionSetup {
        extensions_page: browser.extensions_page.to_owned(),
        page_opened,
        package: package.map(|path| displayable(&path)),
    })
}

/// Chemin à montrer et à coller dans le sélecteur du navigateur : sans le préfixe `\\?\` que
/// Windows ajoute au dossier des ressources (`\\?\C:\Users\...`), illisible pour l'utilisateur.
/// Seuls les chemins de lecteur et UNC sont raccourcis ; les autres restent tels quels.
fn displayable(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if is_drive_path(rest) => rest.to_owned(),
        _ => text.into_owned(),
    }
}

/// `C:\...` : une lettre de lecteur, deux-points, séparateur.
fn is_drive_path(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayable_drops_the_verbatim_prefix_of_windows() {
        let shown = |text: &str| displayable(Path::new(text));
        assert_eq!(
            shown(r"\\?\C:\Users\a\AppData\Local\Tresse\extension\chromium"),
            r"C:\Users\a\AppData\Local\Tresse\extension\chromium"
        );
        assert_eq!(
            shown(r"\\?\UNC\serveur\partage\ext"),
            r"\\serveur\partage\ext"
        );
        // Volume sans lettre, chemin ordinaire, chemin Linux : inchangés.
        assert_eq!(shown(r"\\?\Volume{1}\ext"), r"\\?\Volume{1}\ext");
        assert_eq!(shown(r"C:\Tresse\ext"), r"C:\Tresse\ext");
        assert_eq!(
            shown("/usr/share/tresse-desktop/extension"),
            "/usr/share/tresse-desktop/extension"
        );
        assert_eq!(shown(r"\\?\"), r"\\?\");
    }
}
