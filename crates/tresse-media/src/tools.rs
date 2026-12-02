//! Outils externes épinglés (ADR-0007, NEW-11) : manifeste `tools.toml`, emplacement des outils
//! installés, état.
//!
//! Le manifeste est compilé dans l'application : pour chaque outil et chaque système, version
//! exacte, adresse de la version (jamais `latest`), taille et SHA-256. Il est écrit par
//! `cargo xtask update-tools`, qui vérifie la signature GPG des empreintes de yt-dlp et recoupe
//! chaque empreinte avec celle calculée par GitHub.
//!
//! Chaque outil s'installe dans son dossier versionné (`<outils>/yt-dlp-2026.11.23/`) : une nouvelle
//! version ne touche jamais celle qui tourne, et un dossier présent est un dossier complet (il est
//! renommé à sa place seulement une fois rempli et vérifié).
//!
//! Sous Linux, ffmpeg vient de la distribution (dépendance recommandée des paquets) : les versions
//! Linux publiées par yt-dlp sont des archives `tar.xz`, et les paquets de la distribution reçoivent
//! les correctifs de sécurité.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use tresse_core::{FileName, HttpUrl};

use crate::arguments::ToolPaths;
use crate::checksums::Sha256;

/// Manifeste compilé dans l'application.
pub const MANIFEST: &str = include_str!("../tools.toml");

/// Taille maximale d'un fichier d'outil téléchargé.
pub const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;

/// Un outil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    /// Extraction des vidéos.
    YtDlp,
    /// Moteur JavaScript que yt-dlp utilise pour certains sites.
    Deno,
    /// Fusion et conversion.
    Ffmpeg,
}

impl Tool {
    /// Dans l'ordre d'installation.
    pub const ALL: [Self; 3] = [Self::YtDlp, Self::Deno, Self::Ffmpeg];

    /// Nom affiché.
    pub const fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Deno => "Deno",
            Self::Ffmpeg => "ffmpeg",
        }
    }

    /// Clé du manifeste et préfixe du dossier installé.
    const fn key(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Deno => "deno",
            Self::Ffmpeg => "ffmpeg",
        }
    }

    /// Nom de l'exécutable sous ce système.
    pub const fn executable(self, platform: Platform) -> &'static str {
        match (self, platform) {
            (Self::YtDlp, Platform::WindowsX86_64) => "yt-dlp.exe",
            (Self::YtDlp, Platform::LinuxX86_64) => "yt-dlp",
            (Self::Deno, Platform::WindowsX86_64) => "deno.exe",
            (Self::Deno, Platform::LinuxX86_64) => "deno",
            (Self::Ffmpeg, Platform::WindowsX86_64) => "ffmpeg.exe",
            (Self::Ffmpeg, Platform::LinuxX86_64) => "ffmpeg",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::YtDlp => 0,
            Self::Deno => 1,
            Self::Ffmpeg => 2,
        }
    }
}

/// Système pour lequel des outils sont épinglés.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// Windows 64 bits (x86-64).
    WindowsX86_64,
    /// Linux 64 bits (x86-64).
    LinuxX86_64,
}

impl Platform {
    /// Système courant ; aucun pour un système sans outils épinglés.
    pub const fn current() -> Option<Self> {
        if cfg!(all(windows, target_arch = "x86_64")) {
            Some(Self::WindowsX86_64)
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Self::LinuxX86_64)
        } else {
            None
        }
    }
}

/// Fichier d'une version d'outil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Adresse de la version (https, GitHub).
    pub url: HttpUrl,
    /// Nom du fichier (dernier segment de l'adresse).
    pub file_name: FileName,
    /// Empreinte attendue.
    pub sha256: Sha256,
    /// Taille exacte attendue.
    pub size: u64,
}

impl Asset {
    /// Archive zip (à extraire) ou exécutable seul.
    pub fn is_zip(&self) -> bool {
        self.file_name
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    }
}

/// Version épinglée d'un outil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    /// Version (sert aussi au nom du dossier installé).
    pub version: String,
    /// Fichier pour Windows x86-64.
    pub windows_x86_64: Option<Asset>,
    /// Fichier pour Linux x86-64.
    pub linux_x86_64: Option<Asset>,
}

impl Pinned {
    /// Fichier pour un système ; aucun quand l'outil vient du système.
    pub const fn asset(&self, platform: Platform) -> Option<&Asset> {
        match platform {
            Platform::WindowsX86_64 => self.windows_x86_64.as_ref(),
            Platform::LinuxX86_64 => self.linux_x86_64.as_ref(),
        }
    }
}

/// Manifeste validé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pinned: [Pinned; 3],
}

impl Manifest {
    /// Manifeste compilé dans l'application.
    pub fn builtin() -> Result<Self, ManifestError> {
        Self::parse(MANIFEST)
    }

    /// Lit et valide un manifeste : champs inconnus refusés, versions sans caractère de chemin,
    /// adresses https de `github.com` seulement, empreintes et tailles valides.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let raw: RawManifest =
            toml::from_str(text).map_err(|error| ManifestError(error.message().to_owned()))?;
        Ok(Self {
            pinned: [
                pinned("yt-dlp", raw.yt_dlp)?,
                pinned("deno", raw.deno)?,
                pinned("ffmpeg", raw.ffmpeg)?,
            ],
        })
    }

    /// Version épinglée d'un outil.
    pub const fn pinned(&self, tool: Tool) -> &Pinned {
        match tool {
            Tool::YtDlp => &self.pinned[0],
            Tool::Deno => &self.pinned[1],
            Tool::Ffmpeg => &self.pinned[2],
        }
    }

    /// Manifeste construit en mémoire (tests : adresses locales en http).
    pub fn from_pinned(yt_dlp: Pinned, deno: Pinned, ffmpeg: Pinned) -> Self {
        Self {
            pinned: [yt_dlp, deno, ffmpeg],
        }
    }
}

/// Manifeste invalide (bogue de `cargo xtask update-tools` ou modification à la main).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("manifeste des outils invalide : {0}")]
pub struct ManifestError(String);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    #[serde(rename = "yt-dlp")]
    yt_dlp: RawTool,
    deno: RawTool,
    ffmpeg: RawTool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTool {
    version: String,
    #[serde(rename = "windows-x86_64", default)]
    windows_x86_64: Option<RawAsset>,
    #[serde(rename = "linux-x86_64", default)]
    linux_x86_64: Option<RawAsset>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAsset {
    url: String,
    sha256: String,
    size: u64,
}

fn pinned(key: &str, raw: RawTool) -> Result<Pinned, ManifestError> {
    let invalid = |what: &str| ManifestError(format!("{key} : {what}"));
    if !is_safe_version(&raw.version) {
        return Err(invalid("version invalide"));
    }
    let asset = |raw: Option<RawAsset>| -> Result<Option<Asset>, ManifestError> {
        let Some(raw) = raw else {
            return Ok(None);
        };
        let url = HttpUrl::parse(&raw.url).map_err(|_| invalid("adresse invalide"))?;
        if url.as_url().scheme() != "https" || url.host() != "github.com" {
            return Err(invalid("adresse hors de https://github.com"));
        }
        let file_name = url
            .as_url()
            .path_segments()
            .and_then(|mut segments| segments.next_back())
            .and_then(|name| FileName::new(name).ok())
            .ok_or_else(|| invalid("nom de fichier absent de l'adresse"))?;
        let sha256 = raw
            .sha256
            .parse()
            .map_err(|_| invalid("empreinte invalide"))?;
        if raw.size == 0 || raw.size > MAX_ASSET_BYTES {
            return Err(invalid("taille hors limites"));
        }
        Ok(Some(Asset {
            url,
            file_name,
            sha256,
            size: raw.size,
        }))
    };
    Ok(Pinned {
        version: raw.version,
        windows_x86_64: asset(raw.windows_x86_64)?,
        linux_x86_64: asset(raw.linux_x86_64)?,
    })
}

/// Version utilisable dans un nom de dossier : 1 à 64 caractères ASCII parmi lettres, chiffres,
/// `.`, `_` et `-`, commençant par une lettre ou un chiffre.
pub(crate) fn is_safe_version(version: &str) -> bool {
    (1..=64).contains(&version.len())
        && version.starts_with(|c: char| c.is_ascii_alphanumeric())
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Dossier des outils gérés par Tresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsDir {
    root: PathBuf,
}

impl ToolsDir {
    /// Dossier des outils (créé à la première installation).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Le dossier.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Dossier d'une version installée : `<outils>/<outil>-<version>`.
    pub fn install_dir(&self, tool: Tool, pinned: &Pinned) -> PathBuf {
        self.root.join(format!("{}-{}", tool.key(), pinned.version))
    }

    /// Exécutable d'une version installée.
    pub fn executable(&self, tool: Tool, pinned: &Pinned, platform: Platform) -> PathBuf {
        self.install_dir(tool, pinned)
            .join(tool.executable(platform))
    }

    /// Préfixe des dossiers de toutes les versions d'un outil (anciennes comprises).
    pub(crate) fn version_prefix(tool: Tool) -> String {
        format!("{}-", tool.key())
    }
}

/// Provenance d'un outil disponible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Installé par Tresse depuis la version épinglée.
    Managed,
    /// Fourni par le système (Linux : paquet de la distribution).
    System,
}

/// État d'un outil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolState {
    /// Absent : à installer (ou, sous Linux pour ffmpeg, à installer avec le gestionnaire de
    /// paquets).
    Missing,
    /// Disponible.
    Available {
        /// Exécutable.
        path: PathBuf,
        /// Version épinglée (outil géré) ; aucune pour un outil du système.
        version: Option<String>,
        /// Provenance.
        source: Source,
    },
}

/// État de chaque outil, dans l'ordre d'installation.
pub fn states(dir: &ToolsDir, manifest: &Manifest, platform: Platform) -> [(Tool, ToolState); 3] {
    Tool::ALL.map(|tool| (tool, state(dir, manifest, platform, tool)))
}

fn state(dir: &ToolsDir, manifest: &Manifest, platform: Platform, tool: Tool) -> ToolState {
    let pinned = manifest.pinned(tool);
    if pinned.asset(platform).is_some() {
        let path = dir.executable(tool, pinned, platform);
        return if path.is_file() {
            ToolState::Available {
                path,
                version: Some(pinned.version.clone()),
                source: Source::Managed,
            }
        } else {
            ToolState::Missing
        };
    }
    system_executable(tool.executable(platform)).map_or(ToolState::Missing, |path| {
        ToolState::Available {
            path,
            version: None,
            source: Source::System,
        }
    })
}

/// Outils à donner à yt-dlp ; aucun tant que yt-dlp lui-même manque.
pub fn tool_paths(states: &[(Tool, ToolState); 3]) -> Option<ToolPaths> {
    let path = |tool: Tool| match states.get(tool.index()) {
        Some((_, ToolState::Available { path, .. })) => Some(path.clone()),
        _ => None,
    };
    Some(ToolPaths {
        yt_dlp: path(Tool::YtDlp)?,
        deno: path(Tool::Deno),
        ffmpeg: path(Tool::Ffmpeg),
    })
}

/// Outils à installer : ceux qui ont un fichier épinglé pour ce système et qui manquent.
pub fn missing(dir: &ToolsDir, manifest: &Manifest, platform: Platform) -> Vec<Tool> {
    Tool::ALL
        .into_iter()
        .filter(|&tool| {
            manifest.pinned(tool).asset(platform).is_some()
                && state(dir, manifest, platform, tool) == ToolState::Missing
        })
        .collect()
}

/// Exécutable du système trouvé dans le `PATH` (fichier ordinaire, exécutable sous Unix), avec
/// un chemin absolu.
fn system_executable(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::{Manifest, Platform, Tool, ToolState, ToolsDir, is_safe_version, missing, states};

    const SHA: &str = "2353c41981c5c35e747a262b8d37fbc52d77a42669f754456a841ecd8eee2262";

    fn manifest(extra: &str) -> String {
        format!(
            r#"
            [yt-dlp]
            version = "2026.11.23"
            [yt-dlp.windows-x86_64]
            url = "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp.exe"
            sha256 = "{SHA}"
            size = 100
            [yt-dlp.linux-x86_64]
            url = "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_linux"
            sha256 = "{SHA}"
            size = 100
            [deno]
            version = "v2.9.8"
            [deno.linux-x86_64]
            url = "https://github.com/denoland/deno/releases/download/v2.9.8/deno-x86_64-unknown-linux-gnu.zip"
            sha256 = "{SHA}"
            size = 100
            [ffmpeg]
            version = "autobuild-2026-10-31-18-18"
            {extra}
            "#
        )
    }

    #[test]
    fn the_builtin_manifest_pins_every_tool_for_windows_and_yt_dlp_and_deno_for_linux() {
        let manifest = Manifest::builtin().unwrap();
        for tool in Tool::ALL {
            let pinned = manifest.pinned(tool);
            assert!(pinned.asset(Platform::WindowsX86_64).is_some(), "{tool:?}");
            for asset in [&pinned.windows_x86_64, &pinned.linux_x86_64]
                .into_iter()
                .flatten()
            {
                assert!(asset.url.as_str().contains(&pinned.version), "{tool:?}");
                assert!(!asset.url.as_str().contains("latest"), "{tool:?}");
            }
        }
        for tool in [Tool::YtDlp, Tool::Deno] {
            assert!(manifest.pinned(tool).asset(Platform::LinuxX86_64).is_some());
        }
        assert!(
            manifest
                .pinned(Tool::Ffmpeg)
                .asset(Platform::LinuxX86_64)
                .is_none(),
            "ffmpeg vient de la distribution sous Linux"
        );
    }

    #[test]
    fn a_manifest_outside_pinned_github_https_addresses_is_refused() {
        assert!(Manifest::parse(&manifest("")).is_ok());
        let tampered = [
            manifest("").replace("https://github.com", "http://github.com"),
            manifest("").replace(
                "https://github.com/denoland",
                "https://evil.example/denoland",
            ),
            manifest("").replace("2026.11.23\"\n", "../../x\"\n"),
            manifest("").replace(SHA, "1234"),
            manifest("").replace("size = 100", "size = 0"),
            manifest("unexpected = 1"),
        ];
        for text in tampered {
            assert!(Manifest::parse(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn versions_cannot_escape_the_tools_directory() {
        for good in ["2026.11.23", "v2.9.8", "autobuild-2026-10-31-18-18"] {
            assert!(is_safe_version(good), "{good}");
        }
        for bad in [
            "",
            "..",
            ".hidden",
            "a/b",
            "a\\b",
            "a b",
            &"x".repeat(65),
            "\u{e9}",
        ] {
            assert!(!is_safe_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn installed_tools_are_found_in_their_versioned_directory() {
        let root = tempfile::tempdir().unwrap();
        let dir = ToolsDir::new(root.path());
        let manifest = Manifest::parse(&manifest("")).unwrap();
        let platform = Platform::LinuxX86_64;
        assert_eq!(
            missing(&dir, &manifest, platform),
            [Tool::YtDlp, Tool::Deno]
        );

        let yt_dlp = dir.executable(Tool::YtDlp, manifest.pinned(Tool::YtDlp), platform);
        assert!(yt_dlp.ends_with("yt-dlp-2026.11.23/yt-dlp"));
        std::fs::create_dir_all(yt_dlp.parent().unwrap()).unwrap();
        std::fs::write(&yt_dlp, "x").unwrap();

        assert_eq!(missing(&dir, &manifest, platform), [Tool::Deno]);
        let states = states(&dir, &manifest, platform);
        assert!(matches!(
            &states[0].1,
            ToolState::Available { path, version: Some(v), .. } if *path == yt_dlp && v == "2026.11.23"
        ));
        assert_eq!(states[1].1, ToolState::Missing);
    }
}
