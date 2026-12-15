//! Passage entre les types du domaine (`tresse-core`) et ceux du contrat (`tresse-api`).

use tresse_api as api;
use tresse_core::{
    Category, Compatibility, CookieBrowser, Cookies, DownloadId, ErrorKind, FileName, MediaOptions,
    MediaQuality, RawSettings, SettingField, Settings, Sorting, Subtitles, Theme,
};
use tresse_media::info::Analysis;

use super::media::whole_seconds;

/// Identifiant du contrat.
pub(super) fn id_to_api(id: DownloadId) -> api::DownloadId {
    api::DownloadId(id.to_string())
}

/// Identifiant reçu de l'interface ; inconnu s'il est illisible.
pub(super) fn id_from_api(id: &api::DownloadId) -> Result<DownloadId, api::ApiError> {
    DownloadId::parse(&id.0).map_err(|_| api::ApiError::not_found())
}

pub(super) const fn category_to_api(category: Category) -> api::Category {
    match category {
        Category::Videos => api::Category::Videos,
        Category::Music => api::Category::Music,
        Category::Documents => api::Category::Documents,
        Category::Archives => api::Category::Archives,
        Category::Programs => api::Category::Programs,
        Category::Images => api::Category::Images,
        Category::Other => api::Category::Other,
    }
}

/// Nature d'un échec pour l'interface ; les vidéos (phase 5) et les arrêts n'y arrivent jamais
/// comme échec de fichier, ils prennent la nature la plus proche.
pub(super) const fn failure_kind_to_api(kind: ErrorKind) -> api::FailureKind {
    match kind {
        ErrorKind::Connection | ErrorKind::Cancelled => api::FailureKind::Connection,
        ErrorKind::Timeout => api::FailureKind::Timeout,
        ErrorKind::Server => api::FailureKind::Server,
        ErrorKind::Busy => api::FailureKind::Busy,
        ErrorKind::Forbidden => api::FailureKind::Forbidden,
        ErrorKind::NotFound => api::FailureKind::NotFound,
        ErrorKind::Disk => api::FailureKind::Disk,
        ErrorKind::Content | ErrorKind::Media => api::FailureKind::Content,
    }
}

/// Date RFC 3339 (UTC, à la seconde) d'un instant en millisecondes Unix.
pub(super) fn stamp(unix_millis: u64) -> String {
    let seconds = i64::try_from(unix_millis / 1000).unwrap_or(i64::MAX);
    jiff::Timestamp::from_second(seconds)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_string()
}

const fn quality_to_api(quality: MediaQuality) -> api::MediaQuality {
    match quality {
        MediaQuality::Best => api::MediaQuality::Best,
        MediaQuality::P2160 => api::MediaQuality::P2160,
        MediaQuality::P1440 => api::MediaQuality::P1440,
        MediaQuality::P1080 => api::MediaQuality::P1080,
        MediaQuality::P720 => api::MediaQuality::P720,
        MediaQuality::P480 => api::MediaQuality::P480,
        MediaQuality::P360 => api::MediaQuality::P360,
        MediaQuality::Mp3 => api::MediaQuality::Mp3,
        MediaQuality::M4a => api::MediaQuality::M4a,
    }
}

const fn quality_from_api(quality: api::MediaQuality) -> MediaQuality {
    match quality {
        api::MediaQuality::Best => MediaQuality::Best,
        api::MediaQuality::P2160 => MediaQuality::P2160,
        api::MediaQuality::P1440 => MediaQuality::P1440,
        api::MediaQuality::P1080 => MediaQuality::P1080,
        api::MediaQuality::P720 => MediaQuality::P720,
        api::MediaQuality::P480 => MediaQuality::P480,
        api::MediaQuality::P360 => MediaQuality::P360,
        api::MediaQuality::Mp3 => MediaQuality::Mp3,
        api::MediaQuality::M4a => MediaQuality::M4a,
    }
}

const fn browser_to_api(browser: CookieBrowser) -> api::CookieBrowser {
    match browser {
        CookieBrowser::Firefox => api::CookieBrowser::Firefox,
        CookieBrowser::Chrome => api::CookieBrowser::Chrome,
        CookieBrowser::Edge => api::CookieBrowser::Edge,
        CookieBrowser::Brave => api::CookieBrowser::Brave,
        CookieBrowser::Opera => api::CookieBrowser::Opera,
        CookieBrowser::Vivaldi => api::CookieBrowser::Vivaldi,
    }
}

const fn browser_from_api(browser: api::CookieBrowser) -> CookieBrowser {
    match browser {
        api::CookieBrowser::Firefox => CookieBrowser::Firefox,
        api::CookieBrowser::Chrome => CookieBrowser::Chrome,
        api::CookieBrowser::Edge => CookieBrowser::Edge,
        api::CookieBrowser::Brave => CookieBrowser::Brave,
        api::CookieBrowser::Opera => CookieBrowser::Opera,
        api::CookieBrowser::Vivaldi => CookieBrowser::Vivaldi,
    }
}

/// Réglages pour l'interface.
pub(super) fn settings_to_api(settings: &Settings) -> api::Settings {
    api::Settings {
        max_concurrent_downloads: settings.concurrent_downloads.get(),
        connections_per_download: settings.connections_per_download.get(),
        speed_limit_bytes_per_second: settings
            .speed_limit
            .bytes_per_second()
            .map(std::num::NonZeroU64::get),
        default_save_directory: settings
            .main_folder
            .as_path()
            .to_string_lossy()
            .into_owned(),
        sort_by_category: settings.sorting == Sorting::ByCategory,
        media_quality: quality_to_api(settings.media_quality),
        media_compatibility: match settings.media_compatibility {
            Compatibility::Compatible => api::Compatibility::Compatible,
            Compatibility::BestQuality => api::Compatibility::BestQuality,
        },
        media_subtitles: match settings.media_subtitles {
            Subtitles::None => api::Subtitles::None,
            Subtitles::EmbedFrEn => api::Subtitles::EmbedFrEn,
        },
        playlist_subfolder: settings.playlist_subfolder,
        cookies_from_browser: settings.cookies_from_browser.map(browser_to_api),
        monitor_clipboard: settings.monitor_clipboard,
        auto_retry: settings.auto_retry,
        max_retries: u8::try_from(settings.retry.max_attempts_without_progress())
            .unwrap_or(u8::MAX),
        start_before_confirmation: settings.start_before_confirmation,
        show_progress_window: settings.show_progress_window,
        show_completed_window: settings.show_completed_window,
        show_failure_window: settings.show_failure_window,
        start_with_system: settings.start_with_system,
        record_origin_url: settings.record_origin_url,
        check_updates: settings.check_updates,
        test_versions: settings.test_versions,
        theme: match settings.theme {
            Theme::System => api::ThemePreference::System,
            Theme::Dark => api::ThemePreference::Dark,
            Theme::Light => api::ThemePreference::Light,
        },
    }
}

/// Réglages demandés par l'interface, validés strictement par le domaine (T1.5).
pub(super) fn settings_from_api(settings: &api::Settings) -> Result<Settings, api::ApiError> {
    crate::contract::check_settings(settings)?;
    let raw = RawSettings {
        concurrent_downloads: Some(i64::from(settings.max_concurrent_downloads)),
        connections_per_download: Some(i64::from(settings.connections_per_download)),
        speed_limit_bytes_per_second: Some(
            settings
                .speed_limit_bytes_per_second
                .map_or(0, |limit| i64::try_from(limit).unwrap_or(i64::MAX)),
        ),
        main_folder: Some(settings.default_save_directory.trim().to_owned()),
        sort_by_category: Some(settings.sort_by_category),
        media_quality: Some(quality_from_api(settings.media_quality)),
        media_compatibility: Some(match settings.media_compatibility {
            api::Compatibility::Compatible => Compatibility::Compatible,
            api::Compatibility::BestQuality => Compatibility::BestQuality,
        }),
        media_subtitles: Some(match settings.media_subtitles {
            api::Subtitles::None => Subtitles::None,
            api::Subtitles::EmbedFrEn => Subtitles::EmbedFrEn,
        }),
        playlist_subfolder: Some(settings.playlist_subfolder),
        cookies: Some(
            settings
                .cookies_from_browser
                .map_or(Cookies::None, |browser| {
                    Cookies::From(browser_from_api(browser))
                }),
        ),
        monitor_clipboard: Some(settings.monitor_clipboard),
        start_with_system: Some(settings.start_with_system),
        record_origin_url: Some(settings.record_origin_url),
        check_updates: Some(settings.check_updates),
        test_versions: Some(settings.test_versions),
        auto_retry: Some(settings.auto_retry),
        max_retries: Some(i64::from(settings.max_retries)),
        start_before_confirmation: Some(settings.start_before_confirmation),
        show_progress_window: Some(settings.show_progress_window),
        show_completed_window: Some(settings.show_completed_window),
        show_failure_window: Some(settings.show_failure_window),
        theme: Some(match settings.theme {
            api::ThemePreference::System => Theme::System,
            api::ThemePreference::Dark => Theme::Dark,
            api::ThemePreference::Light => Theme::Light,
        }),
    };
    Settings::validate(&raw).map_err(|fields| {
        let field = fields.first().copied().unwrap_or(SettingField::MainFolder);
        let message = if field == SettingField::MainFolder {
            "Choisissez un dossier principal existant, avec son chemin complet."
        } else {
            "Valeur refusée."
        };
        api::ApiError::invalid(field.contract_name(), message)
    })
}

/// Options d'une vidéo demandées par l'interface ; le titre devient un nom de fichier valide.
pub(super) fn media_options_from_api(options: &api::MediaOptions) -> MediaOptions {
    MediaOptions {
        quality: quality_from_api(options.quality),
        compatibility: match options.compatibility {
            api::Compatibility::Compatible => Compatibility::Compatible,
            api::Compatibility::BestQuality => Compatibility::BestQuality,
        },
        subtitles: match options.subtitles {
            api::Subtitles::None => Subtitles::None,
            api::Subtitles::EmbedFrEn => Subtitles::EmbedFrEn,
        },
        title: options
            .title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(FileName::sanitize),
    }
}

/// Libellé d'une qualité proposée (ceux d'IDM-REA).
const fn quality_label(quality: MediaQuality) -> &'static str {
    match quality {
        MediaQuality::Best => "Meilleure qualité disponible",
        MediaQuality::P2160 => "4K (2160p)",
        MediaQuality::P1440 => "2K (1440p)",
        MediaQuality::P1080 => "Full HD (1080p)",
        MediaQuality::P720 => "HD (720p)",
        MediaQuality::P480 => "480p",
        MediaQuality::P360 => "360p",
        MediaQuality::Mp3 => "Audio seul : MP3",
        MediaQuality::M4a => "Audio seul : M4A",
    }
}

fn quality_choices(analysis: &Analysis, compatibility: Compatibility) -> Vec<api::QualityChoice> {
    analysis
        .offers(compatibility)
        .into_iter()
        .map(|offer| api::QualityChoice {
            quality: quality_to_api(offer.quality),
            label: quality_label(offer.quality).to_owned(),
            estimated_bytes: offer.estimated_bytes,
        })
        .collect()
}

/// Résultat d'une analyse pour l'interface : `qualities` pour le format proposé par défaut,
/// `qualitiesByFormat` pour les deux.
pub(super) fn media_info_to_api(
    analysis: &Analysis,
    compatibility: Compatibility,
) -> api::MediaInfo {
    api::MediaInfo {
        title: analysis.title.clone(),
        site: analysis.page_url.host().to_owned(),
        duration_seconds: analysis.duration_seconds.and_then(whole_seconds),
        qualities: quality_choices(analysis, compatibility),
        qualities_by_format: Some(api::QualitiesByFormat {
            compatible: quality_choices(analysis, Compatibility::Compatible),
            best_quality: quality_choices(analysis, Compatibility::BestQuality),
        }),
        playlist: analysis.is_playlist.then(|| api::PlaylistInfo {
            title: analysis.title.clone(),
            entries: analysis
                .entries
                .iter()
                .zip(1_u32..)
                .map(|(entry, index)| api::PlaylistEntry {
                    index,
                    title: entry.title.clone(),
                    url: entry.url.as_str().to_owned(),
                    duration_seconds: entry.duration_seconds.and_then(whole_seconds),
                })
                .collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{settings_from_api, settings_to_api, stamp};
    use tresse_core::{SaveDir, Settings};

    #[test]
    fn settings_round_trip_through_the_contract() {
        let main = SaveDir::new(std::env::temp_dir().join("Tresse")).unwrap();
        let mut settings = Settings::defaults(&main);
        settings.monitor_clipboard = false;
        let api = settings_to_api(&settings);
        assert_eq!(settings_from_api(&api).unwrap(), settings);
    }

    #[test]
    fn relative_main_folder_is_refused_with_its_field() {
        let main = SaveDir::new(std::env::temp_dir().join("Tresse")).unwrap();
        let mut api = settings_to_api(&Settings::defaults(&main));
        api.default_save_directory = "relatif/Tresse".to_owned();
        let error = settings_from_api(&api).unwrap_err();
        assert_eq!(
            error.fields,
            Some(vec!["defaultSaveDirectory".to_owned()]),
            "{error:?}"
        );
    }

    #[test]
    fn stamps_are_rfc3339_utc_seconds() {
        assert_eq!(stamp(1_796_043_900_123), "2026-11-30T13:05:00Z");
    }
}
