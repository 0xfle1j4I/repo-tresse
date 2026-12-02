//! Données de départ de la simulation : démonstration réaliste, liste vide, ou très grande liste.

use std::path::Path;

use tokio::time::{Duration, Instant};
use tresse_api::{
    Category, DownloadId, DownloadKind, DownloadSnapshot, DownloadStatus, FailureKind,
};

use super::model::{Behavior, SimDownload, Spec, stamp};
use crate::rules::{category_folder, category_of};

/// Jeu de données de départ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// 23 téléchargements variés : en cours, en pause, nouvelle tentative, échec, terminés.
    Demo,
    /// Liste vide (premier lancement).
    Empty,
    /// Beaucoup de téléchargements terminés (test de la liste virtualisée).
    Large(u32),
}

impl Scenario {
    /// Lit `TRESSE_SIMULATION` : `demo` (défaut), `vide`, ou un nombre d'éléments (`10000`).
    pub fn from_env_value(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("vide" | "empty") => Self::Empty,
            Some(number) if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) => {
                Self::Large(number.parse().unwrap_or(10_000).min(100_000))
            }
            _ => Self::Demo,
        }
    }
}

const MIB: u64 = 1024 * 1024;

/// Fabrique les instantanés avec une date de création relative à `wall`.
pub(super) struct Seeder<'a> {
    pub root: &'a Path,
    pub wall: jiff::Timestamp,
    pub now: Instant,
    pub counter: u64,
}

impl Seeder<'_> {
    fn snapshot(
        &mut self,
        name: &str,
        host: &str,
        kind: DownloadKind,
        category: Category,
        minutes_ago: i64,
    ) -> DownloadSnapshot {
        self.counter = self.counter.saturating_add(1);
        let created = self
            .wall
            .checked_sub(jiff::SignedDuration::from_mins(minutes_ago))
            .unwrap_or(self.wall);
        DownloadSnapshot {
            id: DownloadId(uuid::Uuid::new_v4().to_string()),
            display_name: name.to_owned(),
            source_host: host.to_owned(),
            unencrypted: false,
            local_network: false,
            kind,
            category,
            status: DownloadStatus::Queued,
            status_detail: None,
            save_dir: self
                .root
                .join(category_folder(category))
                .to_string_lossy()
                .into_owned(),
            file_name: (kind == DownloadKind::File).then(|| name.to_owned()),
            total_bytes: None,
            downloaded_bytes: 0,
            speed_bytes_per_second: None,
            eta_seconds: None,
            resumable: true,
            segments: None,
            retry_at: None,
            failure: None,
            created_at: stamp(created),
            completed_at: None,
        }
    }

    fn file(&mut self, name: &str, host: &str, total: u64, minutes_ago: i64) -> SimDownload {
        let snap = self.snapshot(
            name,
            host,
            DownloadKind::File,
            category_of(name),
            minutes_ago,
        );
        let seed = self.counter.wrapping_mul(7919);
        SimDownload::new(Spec {
            snap,
            total,
            connections: 8,
            base_speed: 6 * MIB,
            behavior: Behavior::Normal,
            seed,
        })
    }

    fn media(&mut self, title: &str, host: &str, total: u64, minutes_ago: i64) -> SimDownload {
        let snap = self.snapshot(
            title,
            host,
            DownloadKind::Media,
            Category::Videos,
            minutes_ago,
        );
        let seed = self.counter.wrapping_mul(7919);
        SimDownload::new(Spec {
            snap,
            total,
            connections: 1,
            base_speed: 4 * MIB,
            behavior: Behavior::Normal,
            seed,
        })
    }
}

/// Téléchargements de départ.
pub(super) fn seed(scenario: Scenario, seeder: &mut Seeder<'_>) -> Vec<SimDownload> {
    match scenario {
        Scenario::Empty => Vec::new(),
        Scenario::Demo => demo(seeder),
        Scenario::Large(count) => large(seeder, count),
    }
}

fn demo(s: &mut Seeder<'_>) -> Vec<SimDownload> {
    let wall = s.wall;
    let now = s.now;
    let mut out = vec![
        s.file(
            "debian-13-amd64-DVD-1.iso",
            "cdimage.debian.org",
            3994 * MIB,
            6,
        )
        .with_progress(&[100, 92, 100, 55, 81, 63, 48, 71])
        .mark_transferring(),
        s.media(
            "Conférence Rust 2026, épisode 6 (VF)",
            "www.youtube.com",
            812 * MIB,
            4,
        )
        .with_progress(&[64])
        .mark_transferring(),
        s.file(
            "blender-5.0-linux-x64.tar.xz",
            "download.blender.org",
            412 * MIB,
            38,
        )
        .with_progress(&[62, 40, 51, 33, 48, 29, 57, 44]),
        s.file(
            "album-live-2025.zip",
            "fichiers.exemple.org",
            1229 * MIB,
            25,
        )
        .with_progress(&[90, 70, 80, 60, 75, 50, 66, 58])
        .mark_retrying(now, wall, Duration::from_secs(20)),
        s.file("jeu-de-donnees.csv.gz", "data.exemple.org", 96 * MIB, 90)
            .with_progress(&[30, 20, 15, 10, 25, 5, 18, 12])
            .mark_failed(FailureKind::Forbidden),
    ];
    if let Some(paused) = out.get_mut(2) {
        // Statut de démonstration : rien à annoncer, aucun abonné n'existe encore.
        let _ = paused.pause();
    }
    let completed: [(&str, &str, u64, i64); 18] = [
        ("rapport-annuel-2026.pdf", "www.exemple.org", 2, 120),
        ("podcast-episode-142.mp3", "podcasts.exemple.org", 64, 180),
        ("facture-octobre.pdf", "compte.exemple.org", 1, 300),
        ("vacances-2026.zip", "partage.exemple.org", 860, 1440),
        ("logo-final.svg", "studio.exemple.org", 1, 1500),
        ("photo-groupe.jpg", "partage.exemple.org", 6, 1600),
        ("cours-rust-chapitre-3.pdf", "cours.exemple.org", 12, 2000),
        ("installateur-outil.msi", "outils.exemple.org", 48, 2200),
        ("musique-ambiance.flac", "sons.exemple.org", 41, 2600),
        ("presentation.pptx", "www.exemple.org", 9, 3000),
        ("sauvegarde-site.tar.gz", "serveur.exemple.org", 320, 3400),
        ("manuel-utilisateur.epub", "docs.exemple.org", 3, 4000),
        ("tutoriel-svelte.mp4", "videos.exemple.org", 540, 4300),
        ("fond-ecran.png", "images.exemple.org", 8, 5000),
        ("budget-2027.xlsx", "www.exemple.org", 1, 5200),
        ("outil-portable.AppImage", "outils.exemple.org", 95, 6000),
        ("clip-concert.webm", "videos.exemple.org", 210, 6500),
        ("interview-radio.m4a", "sons.exemple.org", 37, 7000),
    ];
    for (name, host, mib, minutes) in completed {
        out.push(
            s.file(name, host, mib.saturating_mul(MIB), minutes)
                .mark_completed(wall),
        );
    }
    out
}

fn large(s: &mut Seeder<'_>, count: u32) -> Vec<SimDownload> {
    const STEMS: [&str; 6] = [
        "archive",
        "document",
        "photo",
        "video",
        "musique",
        "programme",
    ];
    const EXTENSIONS: [&str; 6] = ["zip", "pdf", "jpg", "mp4", "mp3", "msi"];
    let wall = s.wall;
    (0..count)
        .map(|index| {
            let slot = usize::try_from(index % 6).unwrap_or(0);
            let stem = STEMS.get(slot).copied().unwrap_or("fichier");
            let ext = EXTENSIONS.get(slot).copied().unwrap_or("bin");
            let name = format!("{stem}-{index:05}.{ext}");
            let minutes = i64::from(index).saturating_add(1);
            let size = u64::from(index % 400).saturating_add(1).saturating_mul(MIB);
            s.file(&name, "miroir.exemple.org", size, minutes)
                .mark_completed(wall)
        })
        .collect()
}
