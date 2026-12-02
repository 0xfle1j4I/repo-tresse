//! `cargo xtask update-tools [--yt-dlp TAG] [--deno TAG] [--ffmpeg TAG]` : écrit
//! `crates/tresse-media/tools.toml`, le manifeste des outils vidéo épinglés (ADR-0007).
//!
//! Pour chaque outil : la version donnée, sinon la plus récente publiée depuis plus de 72 h (pour
//! ffmpeg, le dernier build d'un mois, que yt-dlp/FFmpeg-Builds garde durablement), avec la taille
//! et le SHA-256 de chaque fichier :
//! - les empreintes viennent du fichier publié avec la version ;
//! - celles de yt-dlp ne sont acceptées qu'après vérification de la signature GPG de ce fichier
//!   avec la clé épinglée `xtask/keys/yt-dlp.asc` (gpgv, trousseau isolé, empreinte de la clé
//!   contrôlée) ;
//! - chaque empreinte est recoupée avec celle que GitHub calcule à la publication (`digest`).
//!
//! Outils du poste : `curl`, `gpg` et `gpgv`. Le manifeste produit est relu par le même code que
//! l'application avant d'être écrit.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use tresse_media::checksums::{self, Sha256};
use tresse_media::tools::Manifest;

/// Manifeste écrit.
const MANIFEST: &str = "crates/tresse-media/tools.toml";
/// Clé publique de signature de yt-dlp (<https://github.com/yt-dlp/yt-dlp/blob/master/public.key>,
/// identique à celle de keys.openpgp.org le 2026-12-01).
const YT_DLP_KEY: &str = "xtask/keys/yt-dlp.asc";
/// Empreinte attendue de cette clé.
const YT_DLP_FINGERPRINT: &str = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";
/// Âge minimal d'une version choisie d'office.
const MIN_AGE_HOURS: i64 = 72;
/// Taille maximale d'un fichier d'empreintes lu.
const MAX_SUMS_BYTES: u64 = 1024 * 1024;

/// Version publiée sur GitHub.
struct Release {
    tag: String,
    published: jiff::Timestamp,
    assets: Vec<Asset>,
}

/// Fichier d'une version.
struct Asset {
    name: String,
    url: String,
    size: u64,
    digest: Option<String>,
}

/// Fichier retenu pour le manifeste.
struct Pinned {
    platform: &'static str,
    url: String,
    sha256: Sha256,
    size: u64,
}

/// Versions demandées.
#[derive(Default)]
struct Choice {
    yt_dlp: Option<String>,
    deno: Option<String>,
    ffmpeg: Option<String>,
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let choice = parse_args(args)?;
    let work = root.join("target").join("xtask-outils");
    if work.exists() {
        fs::remove_dir_all(&work).context("nettoyage du dossier de travail")?;
    }
    fs::create_dir_all(&work)?;

    let (yt_dlp_tag, yt_dlp) = yt_dlp(root, &work, choice.yt_dlp.as_deref())?;
    let (deno_tag, deno) = deno(&work, choice.deno.as_deref())?;
    let (ffmpeg_tag, ffmpeg) = ffmpeg(&work, choice.ffmpeg.as_deref())?;

    let text = render(&[
        ("yt-dlp", &yt_dlp_tag, &yt_dlp),
        ("deno", &deno_tag, &deno),
        ("ffmpeg", &ffmpeg_tag, &ffmpeg),
    ]);
    Manifest::parse(&text).context("le manifeste produit est refusé par tresse-media")?;
    fs::write(root.join(MANIFEST), text).context("écriture du manifeste")?;
    super::say(&format!(
        "[+] {MANIFEST} : yt-dlp {yt_dlp_tag}, Deno {deno_tag}, ffmpeg {ffmpeg_tag}"
    ));
    Ok(())
}

fn parse_args(args: &[String]) -> Result<Choice> {
    let mut choice = Choice::default();
    let mut args = args.iter();
    while let Some(option) = args.next() {
        let value = args
            .next()
            .with_context(|| format!("valeur manquante après {option}"))?
            .clone();
        match option.as_str() {
            "--yt-dlp" => choice.yt_dlp = Some(value),
            "--deno" => choice.deno = Some(value),
            "--ffmpeg" => choice.ffmpeg = Some(value),
            _ => bail!("option inconnue {option:?} ; disponibles : --yt-dlp, --deno, --ffmpeg"),
        }
    }
    Ok(choice)
}

fn yt_dlp(root: &Path, work: &Path, tag: Option<&str>) -> Result<(String, Vec<Pinned>)> {
    let release = choose(&releases("yt-dlp/yt-dlp")?, tag, |_| true)?;
    let sums = download(asset(&release, "SHA2-256SUMS")?, work)?;
    let signature = download(asset(&release, "SHA2-256SUMS.sig")?, work)?;
    verify_signature(root, work, &signature, &sums)?;
    let sums = read_sums(&sums)?;
    let pinned = [
        ("windows-x86_64", "yt-dlp.exe"),
        ("linux-x86_64", "yt-dlp_linux"),
    ]
    .into_iter()
    .map(|(platform, name)| pin(platform, asset(&release, name)?, &sums))
    .collect::<Result<_>>()?;
    Ok((release.tag, pinned))
}

fn deno(work: &Path, tag: Option<&str>) -> Result<(String, Vec<Pinned>)> {
    let release = choose(&releases("denoland/deno")?, tag, |_| true)?;
    let pinned = [
        ("windows-x86_64", "deno-x86_64-pc-windows-msvc.zip"),
        ("linux-x86_64", "deno-x86_64-unknown-linux-gnu.zip"),
    ]
    .into_iter()
    .map(|(platform, name)| {
        let sums = download(asset(&release, &format!("{name}.sha256sum"))?, work)?;
        pin(platform, asset(&release, name)?, &read_sums(&sums)?)
    })
    .collect::<Result<_>>()?;
    Ok((release.tag, pinned))
}

fn ffmpeg(work: &Path, tag: Option<&str>) -> Result<(String, Vec<Pinned>)> {
    let release = choose(&releases("yt-dlp/FFmpeg-Builds")?, tag, is_month_end_build)?;
    let sums = download(asset(&release, "checksums.sha256")?, work)?;
    let zip = release
        .assets
        .iter()
        .find(|a| a.name.starts_with("ffmpeg-N-") && a.name.ends_with("-win64-gpl-shared.zip"))
        .context("archive win64-gpl-shared absente de la version de ffmpeg")?;
    let pinned = vec![pin("windows-x86_64", zip, &read_sums(&sums)?)?];
    Ok((release.tag, pinned))
}

/// Build daté du dernier jour de son mois (`autobuild-2026-10-31-18-18`).
fn is_month_end_build(release: &Release) -> bool {
    let Some(date) = release
        .tag
        .strip_prefix("autobuild-")
        .and_then(|rest| rest.get(..10))
    else {
        return false;
    };
    date.parse::<jiff::civil::Date>()
        .is_ok_and(|date| date == date.last_of_month())
}

/// La version demandée, sinon la plus récente qui convient et qui a plus de 72 h.
fn choose(
    releases: &[Release],
    tag: Option<&str>,
    fits: impl Fn(&Release) -> bool,
) -> Result<Release> {
    let found = if let Some(tag) = tag {
        releases.iter().find(|r| r.tag == tag)
    } else {
        let limit = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(MIN_AGE_HOURS);
        releases
            .iter()
            .filter(|r| r.published <= limit && fits(r))
            .max_by_key(|r| r.published)
    };
    let release = found.with_context(|| match tag {
        Some(tag) => format!("version {tag} introuvable"),
        None => "aucune version publiée depuis plus de 72 h".to_owned(),
    })?;
    Ok(Release {
        tag: release.tag.clone(),
        published: release.published,
        assets: release
            .assets
            .iter()
            .map(|a| Asset {
                name: a.name.clone(),
                url: a.url.clone(),
                size: a.size,
                digest: a.digest.clone(),
            })
            .collect(),
    })
}

fn asset<'a>(release: &'a Release, name: &str) -> Result<&'a Asset> {
    release
        .assets
        .iter()
        .find(|a| a.name == name)
        .with_context(|| format!("{name} absent de la version {}", release.tag))
}

/// Empreinte du fichier publié, recoupée avec celle de GitHub.
fn pin(platform: &'static str, asset: &Asset, sums: &str) -> Result<Pinned> {
    let sha256 = checksums::find(sums, &asset.name)
        .with_context(|| format!("empreinte de {} introuvable", asset.name))?;
    let github = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .with_context(|| format!("GitHub ne donne pas l'empreinte de {}", asset.name))?;
    ensure!(
        github.parse::<Sha256>().ok() == Some(sha256),
        "empreinte de {} différente de celle de GitHub",
        asset.name
    );
    ensure!(
        asset.url.starts_with("https://github.com/"),
        "adresse inattendue pour {}",
        asset.name
    );
    Ok(Pinned {
        platform,
        url: asset.url.clone(),
        sha256,
        size: asset.size,
    })
}

/// Versions publiées (ni brouillon ni préversion), via l'API de GitHub.
fn releases(repo: &str) -> Result<Vec<Release>> {
    let output = Command::new("curl")
        .args([
            "-sSfL",
            "--proto",
            "=https",
            "--retry",
            "5",
            "--retry-all-errors",
            "--retry-delay",
            "2",
            "-H",
            "Accept: application/vnd.github+json",
            &format!("https://api.github.com/repos/{repo}/releases?per_page=100"),
        ])
        .output()
        .context("impossible de lancer curl")?;
    ensure!(
        output.status.success(),
        "versions de {repo} illisibles : {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let json: Value =
        serde_json::from_slice(&output.stdout).context("réponse de GitHub illisible")?;
    let list = json.as_array().context("réponse de GitHub inattendue")?;
    let mut out = Vec::new();
    for release in list {
        if release["draft"].as_bool() != Some(false)
            || release["prerelease"].as_bool() != Some(false)
        {
            continue;
        }
        let (Some(tag), Some(published)) = (
            release["tag_name"].as_str(),
            release["published_at"].as_str(),
        ) else {
            continue;
        };
        let assets = release["assets"]
            .as_array()
            .map(|assets| {
                assets
                    .iter()
                    .filter_map(|a| {
                        Some(Asset {
                            name: a["name"].as_str()?.to_owned(),
                            url: a["browser_download_url"].as_str()?.to_owned(),
                            size: a["size"].as_u64()?,
                            digest: a["digest"].as_str().map(str::to_owned),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(Release {
            tag: tag.to_owned(),
            published: published.parse().context("date de publication illisible")?,
            assets,
        });
    }
    Ok(out)
}

/// Télécharge un petit fichier (empreintes, signature) dans le dossier de travail.
fn download(asset: &Asset, work: &Path) -> Result<PathBuf> {
    ensure!(
        asset.size <= MAX_SUMS_BYTES,
        "{} trop volumineux",
        asset.name
    );
    let path = work.join(&asset.name);
    let status = Command::new("curl")
        .args([
            "-sSfL",
            "--proto",
            "=https",
            "--retry",
            "5",
            "--retry-all-errors",
            "--retry-delay",
            "2",
            "-o",
        ])
        .arg(&path)
        .arg(&asset.url)
        .status()
        .context("impossible de lancer curl")?;
    ensure!(
        status.success(),
        "téléchargement de {} impossible",
        asset.name
    );
    Ok(path)
}

fn read_sums(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    ensure!(
        bytes.len() as u64 <= MAX_SUMS_BYTES,
        "fichier d'empreintes trop volumineux"
    );
    String::from_utf8(bytes).context("fichier d'empreintes illisible")
}

/// Signature GPG des empreintes de yt-dlp, vérifiée avec la seule clé épinglée.
fn verify_signature(root: &Path, work: &Path, signature: &Path, sums: &Path) -> Result<()> {
    let key = root.join(YT_DLP_KEY);
    let home = work.join("gnupg");
    fs::create_dir_all(&home)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;
    }
    let listing = Command::new("gpg")
        .arg("--homedir")
        .arg(&home)
        .args(["--batch", "--with-colons", "--show-keys"])
        .arg(&key)
        .output()
        .context("impossible de lancer gpg")?;
    ensure!(listing.status.success(), "clé de yt-dlp illisible");
    let fingerprints: Vec<String> = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("fpr:"))
        .filter_map(|rest| rest.split(':').find(|field| !field.is_empty()))
        .map(str::to_owned)
        .collect();
    ensure!(
        fingerprints.first().map(String::as_str) == Some(YT_DLP_FINGERPRINT),
        "la clé {YT_DLP_KEY} n'est pas celle de yt-dlp ({fingerprints:?})"
    );
    let keyring = work.join("yt-dlp.gpg");
    let dearmor = Command::new("gpg")
        .arg("--homedir")
        .arg(&home)
        .args(["--batch", "--yes", "--dearmor", "--output"])
        .arg(&keyring)
        .arg(&key)
        .status()
        .context("impossible de lancer gpg")?;
    ensure!(
        dearmor.success(),
        "conversion de la clé de yt-dlp impossible"
    );
    let verified = Command::new("gpgv")
        .arg("--homedir")
        .arg(&home)
        .arg("--keyring")
        .arg(&keyring)
        .arg(signature)
        .arg(sums)
        .output()
        .context("impossible de lancer gpgv")?;
    ensure!(
        verified.status.success(),
        "signature des empreintes de yt-dlp invalide : {}",
        String::from_utf8_lossy(&verified.stderr).trim()
    );
    super::say("[+] signature GPG des empreintes de yt-dlp vérifiée");
    Ok(())
}

fn render(tools: &[(&str, &str, &[Pinned])]) -> String {
    use std::fmt::Write as _;
    let mut text = format!(
        "# Outils vidéo épinglés (ADR-0007), compilés dans tresse-media.\n\
         # Écrit par `cargo xtask update-tools` le {} : ne pas modifier à la main.\n\
         # yt-dlp : empreintes SHA2-256SUMS dont la signature GPG a été vérifiée avec la clé\n\
         # {YT_DLP_KEY} ({YT_DLP_FINGERPRINT}).\n\
         # Chaque empreinte est recoupée avec celle que GitHub calcule à la publication.\n\
         # Linux : ffmpeg vient de la distribution (aucun fichier épinglé).\n",
        jiff::Timestamp::now().strftime("%Y-%m-%d")
    );
    for (key, version, pinned) in tools {
        // Écrire dans une String ne peut pas échouer.
        let _ = write!(text, "\n[{key}]\nversion = \"{version}\"\n");
        for asset in *pinned {
            let _ = write!(
                text,
                "\n[{key}.{}]\nurl = \"{}\"\nsha256 = \"{}\"\nsize = {}\n",
                asset.platform, asset.url, asset.sha256, asset.size
            );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Release, is_month_end_build};

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.to_owned(),
            published: jiff::Timestamp::UNIX_EPOCH,
            assets: Vec::new(),
        }
    }

    #[test]
    fn only_month_end_ffmpeg_builds_are_chosen() {
        assert!(is_month_end_build(&release("autobuild-2026-10-31-18-18")));
        assert!(is_month_end_build(&release("autobuild-2028-02-29-14-21")));
        assert!(!is_month_end_build(&release("autobuild-2026-11-29-21-54")));
        assert!(!is_month_end_build(&release("latest")));
        assert!(!is_month_end_build(&release("autobuild-2026-13-31-00-00")));
    }
}
