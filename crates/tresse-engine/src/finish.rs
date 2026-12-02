//! Fichier partiel, espace disque et fin d'un téléchargement (T2.6, T2.7).

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use tresse_core::{DownloadId, FileName, HttpUrl};

use crate::EngineError;

/// Marge gardée libre sur le disque en plus du fichier.
pub const DISK_MARGIN: u64 = 16 * 1024 * 1024;
/// Suffixes ` (1)` à ` (999)` essayés pour un nom déjà pris.
const MAX_SUFFIX: u32 = 999;

/// Fichier partiel propre au téléchargement : `<nom coupé à 200 octets>.<16 caractères de
/// l'identifiant>.part` (222 octets au plus). Deux téléchargements du même nom n'écrivent jamais
/// dans le même fichier.
pub fn partial_path(dir: &Path, name: &FileName, id: DownloadId) -> PathBuf {
    let simple = id.as_uuid().simple().to_string();
    let suffix = simple.get(16..).unwrap_or(&simple);
    let mut prefix = name.as_str();
    while prefix.len() > 200 {
        let cut = prefix
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        prefix = prefix.get(..cut).unwrap_or_default();
    }
    dir.join(format!("{prefix}.{suffix}.part"))
}

/// Options d'ouverture : jamais de bit exécutable sur un fichier téléchargé (NEW-16).
fn options() -> OpenOptions {
    let options = OpenOptions::new();
    #[cfg(unix)]
    let options = {
        let mut options = options;
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o644);
        options
    };
    options
}

/// Ouvre (ou crée) le fichier partiel ; sans reprise, le vide puis le préalloue à `size`.
pub fn open_partial(path: &Path, size: Option<u64>, resume: bool) -> Result<File, EngineError> {
    let file = options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(!resume)
        .open(path)
        .map_err(EngineError::from_io)?;
    if let (Some(size), false) = (size, resume) {
        file.set_len(size).map_err(EngineError::from_io)?;
    }
    Ok(file)
}

/// Vérifie l'espace libre avant la préallocation (NEW-15) : échec immédiat et clair sinon.
pub fn ensure_space(dir: &Path, needed: u64) -> Result<(), EngineError> {
    let available = fs4::available_space(dir).map_err(EngineError::from_io)?;
    if available < needed.saturating_add(DISK_MARGIN) {
        return Err(EngineError::DiskFull);
    }
    Ok(())
}

/// Réserve le nom final par création exclusive (NEW-05, ENG-07) : `nom.ext`, sinon `nom (1).ext`,
/// `nom (2).ext`... Un fichier existant n'est jamais écrasé.
pub fn reserve_name(dir: &Path, name: &FileName) -> Result<(PathBuf, FileName), EngineError> {
    for suffix in 0..=MAX_SUFFIX {
        let candidate = if suffix == 0 {
            name.clone()
        } else {
            numbered(name, suffix)?
        };
        let path = dir.join(candidate.as_str());
        match options().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok((path, candidate)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(EngineError::from_io(error)),
        }
    }
    Err(EngineError::Disk(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "plus de nom libre",
    )))
}

/// `nom (n).ext` (l'extension est ce qui suit le dernier point).
fn numbered(name: &FileName, n: u32) -> Result<FileName, EngineError> {
    let text = match name.extension() {
        Some(extension) => {
            let stem_len = name.as_str().len() - extension.len() - 1;
            let stem = name.as_str().get(..stem_len).unwrap_or_default();
            format!("{stem} ({n}).{extension}")
        }
        None => format!("{name} ({n})"),
    };
    FileName::new(&text).map_err(|_| EngineError::Disk(io::Error::other("nom numéroté invalide")))
}

/// Façon dont le fichier terminé a rejoint son nom final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// Renommé (même disque) : la marque Web posée sur le fichier partiel l'a suivi.
    Renamed,
    /// Copié depuis un autre disque (dossier de travail, ADR-0017) : marque à reposer.
    Copied,
}

/// Remplace la réservation par le fichier terminé : renommage, ou, depuis un autre disque, copie
/// synchronisée sur le disque puis suppression de l'original (ADR-0017). En cas d'échec de la
/// copie, la réservation est retirée et le fichier de travail reste intact (nouvelle tentative).
pub fn finalize(partial: &Path, reserved: &Path) -> Result<Placed, EngineError> {
    match std::fs::rename(partial, reserved) {
        Ok(()) => Ok(Placed::Renamed),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_across(partial, reserved)?;
            Ok(Placed::Copied)
        }
        Err(error) => Err(EngineError::from_io(error)),
    }
}

/// Copie vers un autre disque, synchronisée, puis suppression de l'original.
pub fn copy_across(source: &Path, reserved: &Path) -> Result<(), EngineError> {
    let copied = std::fs::copy(source, reserved).and_then(|_| {
        options()
            .write(true)
            .open(reserved)
            .and_then(|file| file.sync_all())
    });
    if let Err(error) = copied {
        let _ = std::fs::remove_file(reserved);
        return Err(EngineError::from_io(error));
    }
    std::fs::remove_file(source).map_err(EngineError::from_io)
}

/// Deux dossiers sur le même disque (pas de copie à la fin). En cas de doute : oui.
pub fn same_volume(first: &Path, second: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        match (std::fs::metadata(first), std::fs::metadata(second)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev(),
            _ => true,
        }
    }
    #[cfg(not(unix))]
    {
        // Windows : même lecteur ou même partage.
        first.components().next() == second.components().next()
    }
}

/// Adresse d'origine notée sur un fichier terminé, en plus de la marque Web de Windows (NEW-07,
/// ADR-0015).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OriginNote {
    /// Marque Web seulement (flux `Zone.Identifier` sous Windows) ; rien sous Linux. Par défaut.
    #[default]
    MarkOnly,
    /// Sous Linux aussi : attributs étendus `user.xdg.origin.url` et `user.xdg.referrer.url`
    /// (réglage "Noter l'adresse d'origine des fichiers").
    WithAttributes,
}

/// Attribut étendu de l'adresse d'origine (freedesktop).
pub const ORIGIN_ATTRIBUTE: &str = "user.xdg.origin.url";
/// Attribut étendu de la page d'où vient le lien (freedesktop).
pub const REFERRER_ATTRIBUTE: &str = "user.xdg.referrer.url";

/// Marque un fichier venu d'Internet (NEW-07, ADR-0015), à appeler sur le fichier partiel ou de
/// travail avant qu'il prenne son nom final (la marque le suit au renommage) : sous Windows, flux
/// `Zone.Identifier` (zone Internet) ; sous Linux, attributs étendus si `note` le demande. Adresses
/// sans identifiants, paramètres ni fragment. Un système de fichiers qui refuse (FAT, réseau, pas
/// d'attributs étendus) : la marque manque, sans erreur.
pub fn mark_of_the_web(path: &Path, url: &HttpUrl, referer: Option<&HttpUrl>, note: OriginNote) {
    #[cfg(windows)]
    {
        let _ = note;
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(PathBuf::from(stream), zone_identifier(url, referer));
    }
    #[cfg(target_os = "linux")]
    if note == OriginNote::WithAttributes {
        let _ = xattr::set(
            path,
            ORIGIN_ATTRIBUTE,
            url.redacted().to_string().as_bytes(),
        );
        if let Some(referer) = referer {
            let _ = xattr::set(
                path,
                REFERRER_ATTRIBUTE,
                referer.redacted().to_string().as_bytes(),
            );
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (path, url, referer, note);
}

#[cfg(any(windows, test))]
fn zone_identifier(url: &HttpUrl, referer: Option<&HttpUrl>) -> String {
    use std::fmt::Write as _;
    let mut text = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
    // Écrire dans une String ne peut pas échouer.
    if let Some(referer) = referer {
        let _ = write!(text, "ReferrerUrl={}\r\n", referer.redacted());
    }
    let _ = write!(text, "HostUrl={}\r\n", url.redacted());
    text
}

#[cfg(test)]
mod tests {
    use tresse_core::{DownloadId, FileName, HttpUrl};

    use super::{
        DISK_MARGIN, Placed, copy_across, finalize, numbered, partial_path, reserve_name,
        same_volume, zone_identifier,
    };

    fn name(text: &str) -> FileName {
        FileName::new(text).unwrap()
    }

    #[test]
    fn a_name_of_exactly_two_hundred_bytes_is_kept_whole_in_the_partial_file() {
        let dir = std::env::temp_dir();
        let id = DownloadId::from_uuid(uuid::Uuid::from_u128(1)).unwrap();
        let exact = name(&format!("{}.bin", "a".repeat(196)));
        let path = partial_path(&dir, &exact, id);
        let file = path.file_name().unwrap().to_str().unwrap();
        assert!(file.starts_with(&format!("{}.", exact.as_str())), "{file}");
    }

    #[test]
    fn a_copy_from_another_disk_is_complete_then_the_original_is_removed() {
        let work = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        let partial = work.path().join("film.mkv.0000000000000001.part");
        std::fs::write(&partial, vec![5_u8; 70_000]).unwrap();
        let (reserved, _) = reserve_name(destination.path(), &name("film.mkv")).unwrap();
        copy_across(&partial, &reserved).unwrap();
        assert_eq!(std::fs::read(&reserved).unwrap(), vec![5_u8; 70_000]);
        assert!(!partial.exists());
        // Même disque : simple renommage.
        let again = work.path().join("autre.part");
        std::fs::write(&again, b"x").unwrap();
        let (target, _) = reserve_name(work.path(), &name("autre.bin")).unwrap();
        assert_eq!(finalize(&again, &target).unwrap(), Placed::Renamed);
        assert!(same_volume(work.path(), work.path()));
    }

    #[test]
    fn a_failed_copy_leaves_the_work_file_and_no_broken_result() {
        let work = tempfile::tempdir().unwrap();
        let partial = work.path().join("absent.part");
        let destination = tempfile::tempdir().unwrap();
        let (reserved, _) = reserve_name(destination.path(), &name("absent.bin")).unwrap();
        assert!(copy_across(&partial, &reserved).is_err());
        assert!(!reserved.exists());
    }

    #[test]
    fn the_disk_margin_is_sixteen_mebibytes() {
        assert_eq!(DISK_MARGIN, 16 * 1024 * 1024);
    }

    #[test]
    fn reserving_a_name_in_a_missing_folder_fails_at_once_with_its_cause() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("absent");
        let error = reserve_name(&missing, &name("f.zip")).unwrap_err();
        match error {
            crate::EngineError::Disk(io) => assert_eq!(io.kind(), std::io::ErrorKind::NotFound),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn numbered_names_keep_the_extension() {
        assert_eq!(
            numbered(&name("debian.iso"), 1).unwrap().as_str(),
            "debian (1).iso"
        );
        assert_eq!(
            numbered(&name("archive.tar.gz"), 2).unwrap().as_str(),
            "archive.tar (2).gz"
        );
        assert_eq!(
            numbered(&name("LISEZMOI"), 3).unwrap().as_str(),
            "LISEZMOI (3)"
        );
        assert_eq!(
            numbered(&name(".bashrc"), 1).unwrap().as_str(),
            ".bashrc (1)"
        );
    }

    #[test]
    fn new_05_an_existing_file_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("rapport.pdf"), b"ancien").unwrap();
        let (first, first_name) = reserve_name(dir.path(), &name("rapport.pdf")).unwrap();
        let (second, second_name) = reserve_name(dir.path(), &name("rapport.pdf")).unwrap();
        assert_eq!(first_name.as_str(), "rapport (1).pdf");
        assert_eq!(second_name.as_str(), "rapport (2).pdf");
        assert_ne!(first, second);
        assert_eq!(
            std::fs::read(dir.path().join("rapport.pdf")).unwrap(),
            b"ancien"
        );
    }

    #[test]
    fn partial_files_of_two_downloads_never_collide() {
        let dir = std::env::temp_dir();
        let a = DownloadId::parse("11111111-1111-4111-8111-111111111111").unwrap();
        let b = DownloadId::parse("22222222-2222-4222-8222-222222222222").unwrap();
        let file = name("film.mkv");
        assert_ne!(partial_path(&dir, &file, a), partial_path(&dir, &file, b));
        assert_eq!(
            partial_path(&dir, &file, a).file_name().unwrap(),
            "film.mkv.8111111111111111.part"
        );
        let long = name(&"\u{62a5}".repeat(80));
        let path = partial_path(&dir, &long, a);
        assert!(path.file_name().unwrap().len() <= 222);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn new_07_linux_attributes_only_when_asked_and_without_secrets() {
        use super::{ORIGIN_ATTRIBUTE, OriginNote, REFERRER_ATTRIBUTE, mark_of_the_web};

        let dir = tempfile::tempdir().unwrap();
        let url =
            HttpUrl::parse("https://user:pass@cdn.exemple.org:8443/f.iso?token=abc#x").unwrap();
        let referer = HttpUrl::parse("https://exemple.org/page?id=7").unwrap();
        let quiet = dir.path().join("discret.iso");
        let noted = dir.path().join("note.iso");
        std::fs::write(&quiet, b"x").unwrap();
        std::fs::write(&noted, b"x").unwrap();

        mark_of_the_web(&quiet, &url, Some(&referer), OriginNote::MarkOnly);
        mark_of_the_web(&noted, &url, Some(&referer), OriginNote::WithAttributes);

        assert_eq!(xattr::get(&quiet, ORIGIN_ATTRIBUTE).unwrap(), None);
        assert_eq!(xattr::get(&quiet, REFERRER_ATTRIBUTE).unwrap(), None);
        assert_eq!(
            xattr::get(&noted, ORIGIN_ATTRIBUTE).unwrap().as_deref(),
            Some(&b"https://cdn.exemple.org:8443/f.iso"[..])
        );
        assert_eq!(
            xattr::get(&noted, REFERRER_ATTRIBUTE).unwrap().as_deref(),
            Some(&b"https://exemple.org/page"[..])
        );
    }

    #[test]
    fn new_07_the_zone_identifier_names_the_origin_without_secrets() {
        let url =
            HttpUrl::parse("https://user:pass@cdn.exemple.org:8443/f.iso?token=abc#x").unwrap();
        let referer = HttpUrl::parse("https://exemple.org/page?id=7").unwrap();
        let text = zone_identifier(&url, Some(&referer));
        assert_eq!(
            text,
            "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://exemple.org/page\r\nHostUrl=https://cdn.exemple.org:8443/f.iso\r\n"
        );
    }
}
