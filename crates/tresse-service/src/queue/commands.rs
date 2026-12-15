//! Commandes de l'interface : ajout, capture, démarrage, pause, retrait, confirmation,
//! déplacement, réglages.

use std::path::PathBuf;

use tresse_api::{
    self as api, AddRequest, Affected, ApiError, BackendEvent, CaptureSource, ConfirmRequest,
    MoveRequest, RemoveFiles, RemoveRequest, StartMode,
};
use tresse_core::{
    ByteCount, Category, DownloadEvent, DownloadId, DownloadKind, DownloadState, FileName, HttpUrl,
    RangeSupport, SaveDir, Sorting, category_from_names, save_dir_for,
};
use tresse_store::{StoredDownload, Validators};

use super::convert::{self, id_to_api};
use super::entry::Entry;
use super::runner::Runner;
use super::{Leaving, Queue, answer, now_millis, refused, store_failed};
use crate::handle::{CaptureRequest, Reply};
use crate::rules::parse_http_url;

/// Refus pendant le déplacement d'un fichier terminé.
const MOVING: &str = "Le fichier est en cours de déplacement : réessayez dans un instant.";
/// Titre de page gardé au plus (texte venu du navigateur, affiché en texte brut).
const MAX_TITLE_CHARS: usize = 300;

/// Adresse reçue : messages clairs de `rules` (http/https, longueur, espaces), puis type strict.
pub(super) fn parse_url(text: &str) -> Result<(HttpUrl, Option<FileName>), ApiError> {
    let parsed = parse_http_url(text)?;
    let url = HttpUrl::parse(text.trim())
        .map_err(|_| ApiError::invalid("url", "Cette adresse n'est pas valide."))?;
    let name = parsed.file_name.map(|name| FileName::sanitize(&name));
    Ok((url, name))
}

pub(super) fn chosen_dir(text: Option<&str>) -> Result<Option<SaveDir>, ApiError> {
    match text.map(str::trim) {
        None => Ok(None),
        Some("") => Err(ApiError::invalid("saveDir", "Choisissez un dossier.")),
        Some(dir) => SaveDir::new(dir)
            .map(Some)
            .map_err(|_| ApiError::invalid("saveDir", "Indiquez le chemin complet d'un dossier.")),
    }
}

fn chosen_name(text: Option<&str>) -> Option<FileName> {
    text.map(str::trim)
        .filter(|name| !name.is_empty())
        .map(FileName::sanitize)
}

/// Texte venu du navigateur : sans caractères de contrôle, borné.
fn clean_title(text: Option<&str>) -> Option<String> {
    let cleaned: String = text?
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE_CHARS)
        .collect();
    let cleaned = cleaned.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_owned())
}

pub(super) fn new_id() -> DownloadId {
    loop {
        // Un UUID v4 n'est jamais nul : la boucle ne tourne qu'une fois.
        if let Ok(id) = DownloadId::from_uuid(uuid::Uuid::new_v4()) {
            return id;
        }
    }
}

/// Supprime des fichiers créés par Tresse, sans attendre (un fichier déjà absent n'est pas une
/// erreur ; un fichier encore ouvert ailleurs reste en place).
pub(super) fn delete_files(paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    tokio::task::spawn_blocking(move || {
        for path in paths {
            let _ = super::files::remove_if_present(&path);
        }
    });
}

impl<R: Runner> Queue<R> {
    /// Nouveau téléchargement de fichier, rangé d'après le nom tiré de l'adresse (ou choisi) ;
    /// sans type connu, il sera rangé quand la sonde aura donné le nom du serveur (REL-14).
    fn new_record(
        &self,
        url: HttpUrl,
        url_name: Option<&FileName>,
        chosen: (Option<SaveDir>, Option<FileName>),
        state: DownloadState,
    ) -> StoredDownload {
        let (chosen_dir, chosen_name) = chosen;
        let category = category_from_names(chosen_name.as_ref().or(url_name), None);
        let main = &self.settings.main_folder;
        let unsorted = chosen_dir.is_none()
            && self.settings.sorting == Sorting::ByCategory
            && category == Category::Other;
        StoredDownload {
            id: new_id(),
            url,
            page_url: None,
            file_name: chosen_name,
            save_dir: save_dir_for(main, self.settings.sorting, chosen_dir, category),
            category,
            kind: DownloadKind::File,
            state,
            failure: None,
            plan: None,
            downloaded_without_plan: ByteCount::ZERO,
            announced_size: None,
            ranges: RangeSupport::Unsupported,
            validators: Validators::default(),
            attempts: 0,
            created_at: now_millis(),
            completed_at: None,
            partial_file: None,
            sort_root: unsorted.then(|| main.clone()),
        }
    }

    /// Ajoute une entrée enregistrée ; renvoie son index.
    pub(super) async fn push(&mut self, entry: Entry) -> Result<usize, ApiError> {
        self.handle
            .save_download(entry.stored())
            .await
            .map_err(|error| store_failed(&error))?;
        self.entries.push(entry);
        Ok(self.entries.len().saturating_sub(1))
    }

    pub(super) async fn add(
        &mut self,
        request: AddRequest,
    ) -> Result<api::DownloadSnapshot, ApiError> {
        let (url, url_name) = parse_url(&request.url)?;
        let chosen = (
            chosen_dir(request.save_dir.as_deref())?,
            chosen_name(request.file_name.as_deref()),
        );
        let state = match request.start_mode {
            StartMode::Now => DownloadState::Queued,
            StartMode::Paused => DownloadState::Paused,
        };
        let record = self.new_record(url, url_name.as_ref(), chosen, state);
        let index = self.push(Entry::new(record)).await?;
        self.emit(BackendEvent::DownloadAdded {
            download: self.snapshot(index)?,
        });
        self.fill_queue();
        self.snapshot(index)
    }

    pub(super) async fn capture(
        &mut self,
        request: CaptureRequest,
    ) -> Result<api::DownloadSnapshot, ApiError> {
        let (url, url_name) = parse_url(&request.url)?;
        let page_url = request
            .page_url
            .as_deref()
            .and_then(|page| HttpUrl::parse(page.trim()).ok());
        let chosen = (None, chosen_name(request.file_name.as_deref()));
        let mut record = self.new_record(url, url_name.as_ref(), chosen, DownloadState::Queued);
        record.page_url.clone_from(&page_url);
        let mut entry = Entry::new(record);
        entry.pending = true;
        entry.browser = super::entry::Browser {
            cookie: request.cookie.filter(|cookie| !cookie.trim().is_empty()),
            user_agent: request.user_agent,
        };
        let index = self.push(entry).await?;
        if self.settings.start_before_confirmation && !self.closing {
            // Hors limite : le transfert avance pendant que l'utilisateur décide (comme IDM).
            self.begin(index);
        }
        let download = self.snapshot(index)?;
        self.emit(BackendEvent::CaptureRequested {
            download: download.clone(),
            source: CaptureSource {
                page_title: clean_title(request.page_title.as_deref()),
                site_host: page_url.map(|page| page.host().to_owned()),
            },
        });
        Ok(download)
    }

    fn entry(&self, index: usize) -> Result<&Entry, ApiError> {
        self.entries.get(index).ok_or_else(ApiError::not_found)
    }

    pub(super) async fn start(
        &mut self,
        id: &api::DownloadId,
    ) -> Result<api::DownloadSnapshot, ApiError> {
        let index = self.find_api(id)?;
        let entry = self.entry(index)?;
        if entry.moving {
            return Err(refused(MOVING));
        }
        if entry.record.state == DownloadState::Completed {
            return Err(refused("Ce téléchargement est déjà terminé."));
        }
        if !self.restart(index) {
            return Err(refused("Ce téléchargement est déjà en cours."));
        }
        self.save(index).await?;
        self.changed(index);
        self.fill_queue();
        self.snapshot(index)
    }

    /// Remet en file un téléchargement en pause, en échec ou en attente de nouvelle tentative ; le
    /// compteur d'échecs repart de zéro.
    fn restart(&mut self, index: usize) -> bool {
        if !self.transition(index, DownloadEvent::Start) {
            return false;
        }
        if let Some(entry) = self.entries.get_mut(index) {
            entry.record.failure = None;
            entry.record.attempts = 0;
            entry.retry_due = None;
        }
        true
    }

    pub(super) async fn pause(
        &mut self,
        id: &api::DownloadId,
    ) -> Result<api::DownloadSnapshot, ApiError> {
        let index = self.find_api(id)?;
        let entry = self.entry(index)?;
        if entry.moving {
            return Err(refused(MOVING));
        }
        if entry.record.state == DownloadState::Completed {
            return Err(refused("Ce téléchargement est déjà terminé."));
        }
        if !self.halt(index) {
            return Err(refused("Ce téléchargement n'est pas en cours."));
        }
        self.save(index).await?;
        self.changed(index);
        self.fill_queue();
        self.snapshot(index)
    }

    /// Met en pause : la tentative planifiée est annulée (REL-07), le transfert s'arrête en
    /// gardant sa progression (SVC-02).
    fn halt(&mut self, index: usize) -> bool {
        if !self.transition(index, DownloadEvent::Pause) {
            return false;
        }
        if let Some(entry) = self.entries.get_mut(index) {
            entry.retry_due = None;
            entry.meter.clear();
            if let Some(running) = entry.running.as_mut() {
                running.stop();
            }
        }
        true
    }

    pub(super) async fn start_all(&mut self) -> Affected {
        let mut affected = 0_u32;
        for index in 0..self.entries.len() {
            let eligible = self
                .entries
                .get(index)
                .is_some_and(|entry| !entry.pending && !entry.moving);
            if eligible && self.restart(index) {
                // Base indisponible : l'état en mémoire reste juste, le prochain enregistrement
                // le rattrapera.
                let _ = self.save(index).await;
                self.changed(index);
                affected = affected.saturating_add(1);
            }
        }
        self.fill_queue();
        Affected { affected }
    }

    pub(super) async fn pause_all(&mut self) -> Affected {
        let mut affected = 0_u32;
        for index in 0..self.entries.len() {
            let eligible = self
                .entries
                .get(index)
                .is_some_and(|entry| !entry.pending && !entry.moving);
            if eligible && self.halt(index) {
                let _ = self.save(index).await;
                self.changed(index);
                affected = affected.saturating_add(1);
            }
        }
        Affected { affected }
    }

    pub(super) async fn remove(&mut self, request: &RemoveRequest) -> Result<(), ApiError> {
        let index = self.find_api(&request.id)?;
        self.drop_entry(index, request.files == RemoveFiles::DeleteCompleted)
            .await
    }

    /// Terminés dont le fichier n'est plus sur le disque (NEW-25), vérifiés hors de l'acteur : une
    /// longue liste ou un disque lent ne bloque pas la file. Un fichier dont la présence ne peut pas
    /// être vérifiée (droits) compte comme présent : rien n'est proposé au retrait par erreur.
    pub(super) fn missing_files(&self, reply: Reply<api::MissingFiles>) {
        let finished: Vec<(DownloadId, PathBuf)> = self
            .entries
            .iter()
            .filter(|entry| {
                !entry.pending && !entry.moving && entry.record.state == DownloadState::Completed
            })
            .filter_map(|entry| {
                let name = entry.record.file_name.as_ref()?;
                Some((
                    entry.record.id,
                    entry.record.save_dir.as_path().join(name.as_str()),
                ))
            })
            .collect();
        tokio::task::spawn_blocking(move || {
            let ids = finished
                .into_iter()
                .filter(|(_, path)| matches!(path.try_exists(), Ok(false)))
                .map(|(id, _)| id_to_api(id))
                .collect();
            answer(reply, Ok(api::MissingFiles { ids }));
        });
    }

    /// Téléchargement le plus récent d'une adresse, hors captures en attente et hors `except`.
    fn latest_with(&self, url: &HttpUrl, except: Option<usize>) -> Option<&Entry> {
        self.entries
            .iter()
            .enumerate()
            .rev()
            .find(|(index, entry)| {
                Some(*index) != except && !entry.pending && entry.record.url == *url
            })
            .map(|(_, entry)| entry)
    }

    /// Adresses déjà dans la liste (NEW-27) : la fenêtre Ajouter reprend au lieu de doubler.
    /// O(adresses x téléchargements), bornée par `MAX_FIND_ADDRESSES`.
    pub(super) fn find_by_address(
        &self,
        request: &api::FindByAddressRequest,
    ) -> Result<api::FoundDownloads, ApiError> {
        if request.urls.len() > api::MAX_FIND_ADDRESSES {
            return Err(ApiError::invalid(
                "urls",
                format!("{} adresses au plus à la fois.", api::MAX_FIND_ADDRESSES),
            ));
        }
        let found = request
            .urls
            .iter()
            .filter_map(|text| {
                let (url, _) = parse_url(text).ok()?;
                let entry = self.latest_with(&url, None)?;
                Some(api::FoundDownload {
                    url: text.clone(),
                    download: entry.snapshot(),
                })
            })
            .collect();
        Ok(api::FoundDownloads { found })
    }

    /// Autre téléchargement de la même adresse qu'une capture (NEW-27) : la fenêtre de capture
    /// propose de le reprendre.
    pub(super) fn find_same_address(
        &self,
        id: &api::DownloadId,
    ) -> Result<api::FoundDownloads, ApiError> {
        let index = self.find_api(id)?;
        let url = &self.entry(index)?.record.url;
        let found = self
            .latest_with(url, Some(index))
            .map(|entry| api::FoundDownload {
                url: url.as_str().to_owned(),
                download: entry.snapshot(),
            })
            .into_iter()
            .collect();
        Ok(api::FoundDownloads { found })
    }

    /// Capture annulée : rien de ce qui a été reçu n'est gardé (REL-09).
    pub(super) async fn cancel_pending(&mut self, id: &api::DownloadId) -> Result<(), ApiError> {
        let index = self.find_api(id)?;
        if !self.entry(index)?.pending {
            return Err(refused("Ce téléchargement est déjà dans la liste."));
        }
        self.drop_entry(index, true).await
    }

    /// Retire un téléchargement : le fichier partiel est toujours supprimé, le fichier terminé
    /// seulement si `delete_completed`. Un transfert en cours est arrêté d'abord ; ses fichiers
    /// sont supprimés quand sa tâche a fini.
    async fn drop_entry(&mut self, index: usize, delete_completed: bool) -> Result<(), ApiError> {
        if self.entry(index)?.moving {
            return Err(refused(MOVING));
        }
        let id = self.entry(index)?.record.id;
        self.handle
            .remove(id)
            .await
            .map_err(|error| store_failed(&error))?;
        let mut entry = self.entries.remove(index);
        let completed_file = if delete_completed && entry.record.state == DownloadState::Completed {
            entry
                .record
                .file_name
                .as_ref()
                .map(|name| entry.record.save_dir.as_path().join(name.as_str()))
        } else {
            None
        };
        let partials: Vec<PathBuf> = entry.record.partial_file.take().into_iter().collect();
        // Vidéo : les fichiers de travail de yt-dlp partent aussi (MED-20), jamais un autre fichier.
        let work = super::media::work_of(&entry, self.temp.as_ref());
        entry.awaiting_tools = false;
        if let Some(running) = entry.running.as_mut() {
            running.stop();
            self.leaving.insert(
                id,
                Leaving {
                    delete_completed,
                    partials,
                    work,
                },
            );
        } else {
            delete_files(partials.into_iter().chain(completed_file).collect());
            if let Some((dir, stem)) = work {
                super::media::remove_work_files(dir, stem);
            }
        }
        self.emit(BackendEvent::DownloadRemoved { id: id_to_api(id) });
        self.fill_queue();
        Ok(())
    }

    /// La fenêtre de capture garde le téléchargement : il entre dans la liste avec l'état de son
    /// transfert ; un autre dossier ou un autre nom s'applique tout de suite à un fichier déjà
    /// terminé (REL-11), à la fin du transfert sinon (REL-10).
    pub(super) async fn confirm(
        &mut self,
        request: ConfirmRequest,
        reply: Reply<api::DownloadSnapshot>,
    ) {
        let prepared = self.find_api(&request.id).and_then(|index| {
            if !self.entry(index)?.pending {
                return Err(refused("Ce téléchargement est déjà dans la liste."));
            }
            let dir = chosen_dir(request.save_dir.as_deref())?;
            Ok((index, dir, chosen_name(request.file_name.as_deref())))
        });
        let (index, dir, name) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return answer(reply, Err(error)),
        };
        let completed = self
            .entries
            .get(index)
            .is_some_and(|entry| entry.record.state == DownloadState::Completed);
        if let Some(entry) = self.entries.get_mut(index) {
            entry.pending = false;
            if !completed {
                Self::retarget(entry, dir.clone(), name.clone());
            }
        }
        if let Err(error) = self.save(index).await {
            return answer(reply, Err(error));
        }
        match self.snapshot(index) {
            Ok(download) => self.emit(BackendEvent::DownloadAdded { download }),
            Err(error) => return answer(reply, Err(error)),
        }
        if completed {
            self.emit(BackendEvent::DownloadFinished {
                id: request.id.clone(),
            });
            if dir.is_some() || name.is_some() {
                return self.relocate(index, dir, name, reply);
            }
        }
        self.fill_queue();
        answer(reply, self.snapshot(index));
    }

    /// Nouvelle destination d'un téléchargement pas encore terminé (appliquée à la fin).
    fn retarget(entry: &mut Entry, dir: Option<SaveDir>, name: Option<FileName>) {
        if let Some(dir) = dir {
            entry.record.save_dir = dir;
            entry.record.sort_root = None;
        }
        if let Some(name) = name {
            entry.record.category = category_from_names(Some(&name), None);
            entry.record.file_name = Some(name);
        }
    }

    pub(super) async fn move_download(
        &mut self,
        request: MoveRequest,
        reply: Reply<api::DownloadSnapshot>,
    ) {
        let prepared = self.find_api(&request.id).and_then(|index| {
            if self.entry(index)?.moving {
                return Err(refused(MOVING));
            }
            let dir = chosen_dir(Some(&request.save_dir))?;
            Ok((index, dir, chosen_name(request.file_name.as_deref())))
        });
        let (index, dir, name) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return answer(reply, Err(error)),
        };
        let completed = self
            .entries
            .get(index)
            .is_some_and(|entry| entry.record.state == DownloadState::Completed);
        if completed {
            return self.relocate(index, dir, name, reply);
        }
        if let Some(entry) = self.entries.get_mut(index) {
            Self::retarget(entry, dir, name);
        }
        if let Err(error) = self.save(index).await {
            return answer(reply, Err(error));
        }
        self.changed(index);
        answer(reply, self.snapshot(index));
    }

    /// Déplace tout de suite un fichier terminé ; la réponse part quand le fichier est en place.
    fn relocate(
        &mut self,
        index: usize,
        dir: Option<SaveDir>,
        name: Option<FileName>,
        reply: Reply<api::DownloadSnapshot>,
    ) {
        let Some(entry) = self.entries.get(index) else {
            return answer(reply, Err(ApiError::not_found()));
        };
        let Some(current) = entry.record.file_name.clone() else {
            return answer(reply, Err(refused("Ce fichier n'a pas encore de nom.")));
        };
        let from = entry.record.save_dir.as_path().join(current.as_str());
        let dir = dir.unwrap_or_else(|| entry.record.save_dir.clone());
        self.spawn_move(index, from, dir, name.unwrap_or(current), Some(reply));
        self.changed(index);
    }

    pub(super) async fn update_settings(
        &mut self,
        requested: &api::Settings,
    ) -> Result<api::Settings, ApiError> {
        let settings = convert::settings_from_api(requested)?;
        self.handle
            .save_settings(settings.clone())
            .await
            .map_err(|error| store_failed(&error))?;
        self.runner.set_limit(settings.speed_limit);
        let before = (self.settings.check_updates, self.settings.test_versions);
        self.settings = settings;
        self.on_update_settings(before);
        let current = convert::settings_to_api(&self.settings);
        self.emit(BackendEvent::SettingsChanged {
            settings: current.clone(),
        });
        // Plus de places : la file avance tout de suite ; moins : les transferts en cours finissent.
        self.fill_queue();
        Ok(current)
    }
}
