//! Règles du contrat partagées par la simulation et le service réel : liste filtrée et paginée,
//! contrôle des réglages demandés, regroupement des états du panneau latéral, classement des liens.

use tresse_api::{
    ApiError, Category, ClassifyResult, DownloadSnapshot, DownloadStatus, LinkKind, ListFilter,
    ListPage, ListRequest, Settings, StatusFilter,
};

use crate::rules::{category_of, is_media_site, is_stream_name, parse_http_url};

/// Taille de page maximale (`listDownloads`).
pub(crate) const MAX_PAGE: u32 = 500;

/// Vrai si `status` appartient au filtre du panneau latéral.
pub(crate) fn matches_status(status: DownloadStatus, filter: StatusFilter) -> bool {
    match filter {
        StatusFilter::All => true,
        StatusFilter::Active => matches!(
            status,
            DownloadStatus::Queued
                | DownloadStatus::Connecting
                | DownloadStatus::Downloading
                | DownloadStatus::Retrying
        ),
        StatusFilter::Completed => status == DownloadStatus::Completed,
        StatusFilter::Unfinished => {
            matches!(status, DownloadStatus::Paused | DownloadStatus::Failed)
        }
    }
}

/// Page de la liste : `newest_first` est déjà dans l'ordre (plus récent d'abord), sans les captures
/// en attente de confirmation.
pub(crate) fn page(
    newest_first: impl Iterator<Item = DownloadSnapshot>,
    request: &ListRequest,
) -> ListPage {
    let filter = request.filter.clone().unwrap_or(ListFilter {
        status: None,
        category: None,
        search: None,
    });
    let search = filter
        .search
        .as_deref()
        .map(str::to_lowercase)
        .filter(|s| !s.is_empty());
    let matching: Vec<DownloadSnapshot> = newest_first
        .filter(|d| filter.status.is_none_or(|s| matches_status(d.status, s)))
        .filter(|d| filter.category.is_none_or(|c| d.category == c))
        .filter(|d| {
            search
                .as_deref()
                .is_none_or(|text| d.display_name.to_lowercase().contains(text))
        })
        .collect();
    let total = u32::try_from(matching.len()).unwrap_or(u32::MAX);
    let offset = usize::try_from(request.offset.unwrap_or(0)).unwrap_or(usize::MAX);
    let limit = usize::try_from(request.limit.unwrap_or(100).clamp(1, MAX_PAGE)).unwrap_or(100);
    ListPage {
        items: matching.into_iter().skip(offset).take(limit).collect(),
        total,
    }
}

/// Contrôle d'une demande de réglages, avec les messages attendus par l'interface.
pub(crate) fn check_settings(settings: &Settings) -> Result<(), ApiError> {
    if !(1..=10).contains(&settings.max_concurrent_downloads) {
        return Err(ApiError::invalid(
            "maxConcurrentDownloads",
            "De 1 à 10 téléchargements simultanés.",
        ));
    }
    if !(1..=16).contains(&settings.connections_per_download) {
        return Err(ApiError::invalid(
            "connectionsPerDownload",
            "De 1 à 16 connexions par téléchargement.",
        ));
    }
    if !(1..=100).contains(&settings.max_retries) {
        return Err(ApiError::invalid("maxRetries", "De 1 à 100 tentatives."));
    }
    if settings
        .speed_limit_bytes_per_second
        .is_some_and(|limit| limit < 64 * 1024)
    {
        return Err(ApiError::invalid(
            "speedLimitBytesPerSecond",
            "Une limite doit être d'au moins 64 Kio/s.",
        ));
    }
    if settings.default_save_directory.trim().is_empty() {
        return Err(ApiError::invalid(
            "defaultSaveDirectory",
            "Choisissez un dossier principal.",
        ));
    }
    Ok(())
}

/// Classe une adresse avant le téléchargement (SVC-03) : page d'un site vidéo ou liste de lecture
/// de flux -> vidéo à extraire ; sinon fichier, rangé d'après l'extension du nom tiré de l'adresse.
pub(crate) fn classify(url: &str) -> Result<ClassifyResult, ApiError> {
    let parsed = parse_http_url(url)?;
    let media =
        is_media_site(&parsed.host) || parsed.file_name.as_deref().is_some_and(is_stream_name);
    let (kind, category) = if media {
        (LinkKind::Media, Category::Videos)
    } else {
        (
            LinkKind::File,
            parsed
                .file_name
                .as_deref()
                .map_or(Category::Other, category_of),
        )
    };
    Ok(ClassifyResult {
        kind,
        category,
        file_name: parsed.file_name,
    })
}

#[cfg(test)]
mod tests {
    use tresse_api::LinkKind;

    use super::classify;

    #[test]
    fn med_18_recognizes_media_sites() {
        for (url, media) in [
            ("https://www.youtube.com/watch?v=1yuZvsJh_lU", true),
            ("https://youtu.be/1yuZvsJh_lU", true),
            ("https://music.youtube.com/watch?v=x", true),
            ("https://www.tiktok.com/@a/video/1", true),
            ("https://cdn.example.com/live/master.m3u8?token=1", true),
            ("https://example.com/setup.exe", false),
            ("https://notyoutube.com/watch", false),
        ] {
            let kind = classify(url).unwrap().kind;
            assert_eq!(kind == LinkKind::Media, media, "{url}");
        }
    }
}
