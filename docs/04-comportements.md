# Catalogue des comportements (contrat de parité)

Ce catalogue est la spécification de Tresse v1. Chaque ligne est un comportement observable, avec son
identifiant, sa source dans IDM-REA 1.1.0 et le test Rust qui le prouvera.

Règles :
- Le nom du test Rust commence par l'identifiant en minuscules, par exemple
  `eng_01_downloads_file_over_several_connections`. `cargo xtask behaviors` compare ce fichier aux tests
  et liste ce qui manque.
- Un comportement est "fait" quand son test est vert sous Windows ET sous Linux en CI.
- Statuts : `A FAIRE`, `EN COURS`, `FAIT`, `MODIFIE` (change volontairement, ADR citée),
  `REPORTE` (hors v1).
- Sources C# : `tests/DownloadManager.Core.Tests/*.cs` ; sources extension : `extension/tests/rules.test.js`.

## 1. Moteur HTTP (DownloadEngineTests.cs)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| ENG-01 | Un fichier est téléchargé sur plusieurs connexions et le résultat est identique octet pour octet | Downloads_file_over_several_connections | FAIT |
| ENG-02 | Sans prise en charge des plages d'octets, repli sur une seule connexion | Falls_back_to_a_single_connection_without_range_support | FAIT |
| ENG-03 | Taille inconnue (pas de Content-Length) : la fin du flux marque la fin du fichier | Handles_unknown_content_length | FAIT |
| ENG-04 | Une connexion coupée reprend sans perdre ce qui est déjà reçu | Retries_dropped_connections_without_losing_progress | FAIT |
| ENG-05 | Pause puis reprise : le téléchargement continue là où il s'était arrêté | Pause_then_resume_continues_where_it_stopped | FAIT |
| ENG-06 | Une connexion libre prend la moitié du reste du segment le plus long (découpage dynamique) | Free_connection_takes_over_half_of_a_slow_segment | FAIT |
| ENG-07 | Le nom vient de Content-Disposition, et un fichier existant n'est jamais écrasé ("nom (1).ext") | Uses_file_name_from_content_disposition_and_never_overwrites | FAIT |
| ENG-08 | Une page HTML (non proposée en pièce jointe) n'est jamais enregistrée à la place du fichier | Refuses_to_save_a_web_page_as_a_file | FAIT |
| ENG-09 | Un HTML proposé en pièce jointe est bien téléchargé | Downloads_html_offered_as_attachment | FAIT |
| ENG-10 | Un fichier vide (416 sur la plage 0-0) est téléchargé correctement | Downloads_empty_file | FAIT |
| ENG-11 | Un fichier introuvable (404) échoue sans nouvelle tentative | Missing_file_fails_without_retrying | FAIT |
| ENG-12 | La limite de vitesse globale ralentit bien le transfert | Speed_limit_slows_down_the_transfer | FAIT |

## 2. File d'attente et service (DownloadServiceTests.cs)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| SVC-01 | La file respecte le nombre de téléchargements simultanés et l'état survit à un redémarrage | Queue_respects_concurrency_limit_and_state_survives_restart | FAIT |
| SVC-02 | La pause garde la progression, "Démarrer" reprend | Pause_keeps_progress_and_start_resumes | FAIT |
| SVC-03 | Une adresse est classée (fichier direct ou vidéo à extraire) avant le téléchargement | Classifies_links_before_downloading | FAIT |

## 3. Réglages et erreurs (ReliabilityTests.cs, classes SettingsTests et DownloadErrorsTests)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| SET-01 | Un dossier venant d'un autre PC (inexistant ici) est remplacé par les Téléchargements de l'utilisateur | Un_dossier_d_un_autre_PC_est_remplace_par_les_telechargements_de_l_utilisateur | FAIT |
| ERR-01 | Les statuts HTTP sont classés : 503 et 429 = serveur saturé, 500 = erreur serveur, 403 = accès refusé, 404 = introuvable | Classifies_http_status | FAIT |
| ERR-02 | Les erreurs réseau, disque et "expliquées" sont classées (un disque plein n'est jamais une coupure réseau) | Classifies_network_disk_and_explained_errors | FAIT |
| ERR-03 | Seules les erreurs passagères sont réessayées | Retries_passing_errors_only | FAIT |
| ERR-04 | L'attente double après chaque échec (5 s, 10 s, 20 s...) jusqu'à une minute | Waits_longer_after_each_failure_up_to_a_minute | FAIT |
| ERR-05 | Les erreurs de yt-dlp sont classées comme les erreurs HTTP | Classifies_yt_dlp_errors | FAIT |

## 4. Fiabilité (ReliabilityTests.cs, classe ReliabilityTests)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| REL-01 | Un serveur qui limite les connexions n'arrête pas le téléchargement : les autres reprennent les segments | Server_limiting_connections_does_not_stop_the_download | FAIT |
| REL-02 | Un serveur qui refuse momentanément la reprise ne fait pas perdre la progression | Server_refusing_to_resume_keeps_the_progress | FAIT |
| REL-03 | Une page d'erreur à la place du fichier, après un début réussi, signifie un lien expiré | Error_page_instead_of_the_file_means_an_expired_link | FAIT |
| REL-04 | Un téléchargement interrompu repart tout seul après une attente | Interrupted_download_restarts_by_itself | FAIT |
| REL-05 | Un fichier introuvable échoue tout de suite, avec sa raison | Missing_file_fails_at_once_with_its_reason | FAIT |
| REL-06 | Abandon après le nombre de tentatives consécutives sans progrès autorisé | Gives_up_after_the_allowed_attempts | FAIT |
| REL-07 | Mettre en pause annule la tentative planifiée | Pausing_cancels_the_planned_retry | FAIT |
| REL-08 | Un téléchargement commencé avant la confirmation reste hors de la liste | Download_started_before_confirmation_stays_out_of_the_list | FAIT |
| REL-09 | Annuler la confirmation supprime le fichier partiel | Cancelled_confirmation_deletes_the_partial_file | FAIT |
| REL-10 | Le dossier et le nom peuvent changer pendant le téléchargement | Folder_and_name_can_change_while_downloading | FAIT |
| REL-11 | Un fichier déjà terminé est déplacé quand on confirme un autre dossier | Completed_file_is_moved_when_confirmed_elsewhere | FAIT |
| REL-12 | Les vidéos insistent sur les erreurs réseau (relances de yt-dlp puis de l'application) | Media_downloads_insist_on_network_errors | FAIT |
| REL-13 | Les fichiers sont rangés dans le dossier de leur type | Files_are_sorted_into_the_folder_of_their_type | FAIT |
| REL-14 | Le nom donné par le serveur choisit le dossier quand l'adresse ne le dit pas | The_name_given_by_the_server_chooses_the_folder | FAIT |
| REL-15 | Un dossier choisi à la main est toujours respecté | A_folder_chosen_by_hand_is_kept | FAIT |
| REL-16 | Le rangement par type peut être désactivé | Sorting_can_be_turned_off | FAIT |
| REL-17 | Vidéos et musique ont leurs propres dossiers | Videos_and_music_get_their_own_folders | FAIT |
| REL-18 | Les dossiers de catégories sont créés dans le dossier principal | Category_folders_are_created_inside_the_main_folder | FAIT |
| REL-19 | Un téléchargement non rangé garde son dossier principal après un redémarrage | An_unsorted_download_keeps_its_main_folder_after_a_restart | FAIT |

## 5. Vidéos et musique (MediaTests.cs)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| MED-01 | Les flux vidéo et audio se combinent en une seule progression | Combines_video_and_audio_streams_into_one_progress | FAIT |
| MED-02 | Un flux déjà présent sur le disque compte comme téléchargé | Stream_already_on_disk_counts_as_fully_downloaded | FAIT |
| MED-03 | Les sous-titres et les lignes sans rapport sont ignorés | Ignores_subtitles_and_unrelated_lines | FAIT |
| MED-04 | L'estimation sert quand la taille exacte est inconnue | Uses_estimate_when_exact_size_is_unknown | FAIT |
| MED-05 | "Compatible 1080p" préfère H.264 + AAC en MP4 | Compatible_1080p_prefers_h264_and_aac_in_mp4 | FAIT |
| MED-06 | Meilleure qualité sans compatibilité : ordre de yt-dlp, en MKV | Best_quality_without_compatibility_keeps_yt_dlp_order_in_mkv | FAIT |
| MED-07 | MP3 : extraction audio avec pochette | Mp3_extracts_audio_with_cover | FAIT |
| MED-08 | Le fichier porte le titre choisi | File_is_named_after_the_chosen_title | FAIT |
| MED-09 | Les titres longs sont raccourcis | Long_titles_are_shortened | FAIT |
| MED-10 | Le fichier d'empreintes : la ligne de l'asset exact est trouvée | Finds_the_line_of_the_exact_asset | FAIT |
| MED-11 | Un fichier qui ne contient qu'une empreinte, dans un autre format, est accepté | Accepts_a_file_with_a_single_hash_in_another_layout | FAIT |
| MED-12 | Plusieurs empreintes sans nom correspondant : refus de deviner | Refuses_to_guess_between_several_hashes | FAIT |
| MED-13 | Une vidéo et ses qualités sont lues depuis le JSON de yt-dlp | Reads_a_single_video_with_its_qualities | FAIT |
| MED-14 | Les tailles sont estimées comme yt-dlp choisirait les flux | Estimates_sizes_like_yt_dlp_would_choose | FAIT |
| MED-15 | Les entrées d'une playlist sont lues | Reads_playlist_entries | FAIT |
| MED-16 | Les erreurs courantes de yt-dlp sont traduites en français | Translates_common_errors | FAIT |
| MED-17 | Un message inconnu est gardé, sans le préfixe de l'extracteur | Keeps_unknown_messages_without_extractor_prefix | FAIT |
| MED-18 | Les sites vidéo connus sont reconnus | Recognizes_media_sites | FAIT |
| MED-19 | Les fichiers sont classés par extension | Classifies_files_by_extension | FAIT |
| MED-20 | Retirer une vidéo ne supprime que les restes de yt-dlp | Removing_a_media_download_deletes_only_yt_dlp_leftovers | FAIT |
| MED-21 | Un téléchargement vidéo survit à un redémarrage | Media_download_survives_a_restart | FAIT |

## 6. Navigateur (BrowserTests.cs)

| ID | Comportement | Test C# d'origine | Statut |
|---|---|---|---|
| BRW-01 | Les cookies ne suivent jamais une redirection vers un autre site | Cookies_never_follow_a_redirect_to_another_site | FAIT |
| BRW-02 | Les cookies suivent une redirection sur le même site | Cookies_follow_a_redirect_on_the_same_site | FAIT |
| BRW-03 | Messages natifs : longueur sur 4 octets puis JSON UTF-8 | Native_messages_are_length_prefixed_utf8 | FAIT |
| BRW-04 | Un message natif tronqué est refusé | Truncated_native_message_is_rejected | FAIT |
| BRW-05 | Le contexte du navigateur devient des en-têtes (Referer, Cookie, User-Agent) | Request_turns_browser_context_into_headers | FAIT |
| BRW-06 | Messages invalides et adresses non http(s) refusés | Rejects_invalid_messages_and_unsafe_urls | FAIT |
| BRW-07 | Une vidéo reçoit la page d'origine mais jamais les cookies | Media_downloads_get_referrer_but_never_cookies | FAIT |
| BRW-08 | Le canal local transporte une requête et sa réponse | Pipe_carries_a_request_and_its_reply | FAIT |
| BRW-09 | L'hôte natif relaie les messages du navigateur à l'application | Native_host_relays_browser_messages_to_the_application | FAIT |
| BRW-10 | L'hôte natif répond à "ping" sans démarrer l'application | Native_host_answers_ping_without_starting_the_application | FAIT |

## 7. Extension (extension/tests/rules.test.js, portés en TypeScript)

| ID | Comportement | Statut |
|---|---|---|
| EXT-01 | Capture les types de fichiers de la liste | FAIT |
| EXT-02 | Laisse au navigateur ce qui n'est pas dans la liste | FAIT |
| EXT-03 | Sans extension, se fie au type annoncé | FAIT |
| EXT-04 | Ignore blob:, data: et les sites exclus | FAIT |
| EXT-05 | Respecte la taille minimale | FAIT |
| EXT-06 | Lit les extensions et les listes des réglages | FAIT |
| EXT-07 | Reconnaît les sites vidéo | FAIT |
| EXT-08 | N'analyse d'avance que les pages d'une vidéo précise | FAIT |
| EXT-09 | Reconnaît les sites d'une liste, sous-domaines compris | FAIT |
| EXT-10 | Repère les flux vidéo utiles et ignore les morceaux | FAIT |
| EXT-11 | Calcule la taille totale d'une réponse partielle | FAIT |
| EXT-12 | Garde les flux d'un onglet sans doublon et choisit le meilleur | FAIT |
| EXT-13 | Choisit les flux du lecteur cliqué, puis ceux du dernier lecteur chargé | FAIT |
| EXT-14 | Nettoie le titre de la page | FAIT |
| EXT-15 | Nomme une vidéo d'après la page, l'épisode et la langue sélectionnés | FAIT |
| EXT-16 | Ajoute l'extension d'un fichier vidéo direct | FAIT |
| EXT-17 | Formate les tailles | FAIT |
| EXT-18 | Reconnaît les liens magnet complets -> v1 : les liens magnet restent au navigateur | MODIFIE (ADR-0009) |
| EXT-19 | Les fichiers .torrent restent capturés -> v1 : retirés des types capturés par défaut | MODIFIE (ADR-0009) |

## 8. Comportements sans test automatique dans IDM-REA (à couvrir par e2e ou recette manuelle)

| ID | Comportement (README d'IDM-REA) | Vérification prévue | Côté | Statut |
|---|---|---|---|---|
| UI-01 | Fenêtre de suivi : progression par segment, vitesse, temps restant, reprise possible, Pause/Reprendre, Ouvrir le dossier, Masquer | e2e WebDriver | frontend | FAIT |
| UI-02 | Fenêtre "Téléchargement terminé" : Ouvrir, Ouvrir le dossier, "Ne plus afficher" | e2e | frontend | FAIT |
| UI-03 | Alerte d'échec : nature, message du serveur, tentatives, ce qui est conservé, conseil, "Réessayer" | e2e | frontend | FAIT |
| UI-04 | Playlists et lots de liens n'ouvrent pas une fenêtre par élément | e2e | frontend | FAIT |
| UI-05 | Panneau latéral : filtres par état et par catégorie, avec compteurs | e2e | frontend | FAIT |
| UI-06 | Recherche dans la liste (Ctrl+F) | e2e | frontend | FAIT |
| UI-07 | Surveillance du presse-papiers : bandeau "Télécharger" sur un lien copié | recette manuelle (Wayland) | backend + frontend | FAIT |
| UI-08 | Instance unique : relancer l'application (ou lui passer une adresse) réveille la fenêtre | test d'intégration | backend + frontend | FAIT |
| UI-09 | Raccourcis : Ctrl+N, Ctrl+F, Suppr, double-clic (ouvrir ou suivre) | e2e | frontend | FAIT |
| UI-10 | Réglages par onglets ; version affichée dans le titre des réglages | e2e | frontend | FAIT |
| UI-11 | Bouton Dossier : ouvre le dossier principal ou celui de la catégorie affichée | recette manuelle | frontend | EN COURS |
| UI-12 | Fenêtre de capture : Télécharger, Plus tard, Annuler, avec téléchargement commencé avant validation ; fermée sans choix = Plus tard | e2e | frontend | FAIT |
| UI-13 | Fenêtre vidéo : qualités et tailles estimées, MP4 compatible, audio seul vers Musique, sous-titres, playlist à cocher | e2e avec faux yt-dlp | frontend | FAIT |
| UI-14 | Fenêtre des liens : liste filtrable à cocher | e2e | frontend | FAIT |
| EXT-20 | Bouton "Télécharger cette vidéo" au survol, menu des flux repérés, masquage par vidéo et par site | recette manuelle | backend (extension) | EN COURS |
| EXT-21 | Menus contextuels : lien, vidéo, vidéo de la page, liens sélectionnés, tous les liens | recette manuelle | backend (extension) | A FAIRE |
| EXT-22 | Fenêtre de l'extension : état de la liaison, activation de la capture et du bouton, flux de l'onglet | recette manuelle | backend (extension) | EN COURS |
| EXT-23 | Page d'options : types capturés, sites exclus, taille minimale | recette manuelle | backend (extension) | A FAIRE |
| EXT-24 | Si l'application est injoignable, le navigateur garde son téléchargement | test du service worker (API chrome simulée, hôte absent) | backend (extension) | FAIT |
| EXT-25 | Alt + clic : le navigateur télécharge lui-même | test du service worker + recette manuelle (touche Alt) | backend (extension) | EN COURS |
| EXT-26 | Fil TikTok ("Pour toi", "Abonnements", "Explorer") : le bouton envoie la vidéo affichée, rebâtie d'après le numéro de son lecteur | test unitaire (règles) + recette manuelle | backend (extension) | FAIT |

## 9. Nouveaux comportements (corrections et sécurité)

Issus de l'analyse d'IDM-REA (2026-11-30) et de la recherche (`01-recherche.md`).

| ID | Comportement | Origine | Statut |
|---|---|---|---|
| NEW-01 | Les cookies ne sont jamais écrits en clair : trousseau du système quand il existe (effacés à la fin du téléchargement), sinon mémoire seulement | IDM-REA les écrit dans downloads.json (`JsonStore.cs:121`) | FAIT |
| NEW-02 | Une redirection qui change de schéma (https -> http), d'hôte ou de port retire Cookie et Authorization | IDM-REA ne compare que l'hôte (`RemoteFileProbe.cs:131`) | FAIT |
| NEW-03 | Chaque reprise de segment envoie If-Range (validateur fort) : un fichier changé repart proprement au lieu de mélanger deux versions | bonne pratique HTTP (RFC 9110) | FAIT |
| NEW-04 | La progression enregistrée ne dépasse jamais les données synchronisées sur le disque | IDM-REA compte les octets dès l'écriture en cache (`DownloadEngine.cs:466`) | FAIT |
| NEW-05 | Le nom final est réservé par création exclusive : deux téléchargements du même nom ne s'écrasent jamais | course possible entre `File.Exists` et `File.Move` | FAIT |
| NEW-06 | Les caractères de contrôle et de direction (U+202A à U+202E, U+2066 à U+2069, U+200E, U+200F) sont retirés des noms ; noms normalisés en NFC | MITRE T1036.002 (usurpation d'extension) | FAIT |
| NEW-07 | Windows : flux Zone.Identifier (ZoneId=3) sur chaque fichier terminé ; Linux : attribut user.xdg.origin.url seulement si l'option est activée, sans identifiants ni paramètres | Mark-of-the-Web | FAIT |
| NEW-08 | Entrées bornées : requête d'extension <= 1 Mio (liens : 8 Mio et 5 000 liens), réponse <= 1 Mio, ligne de yt-dlp <= 1 Mio, JSON d'analyse <= 64 Mio | IDM-REA lit sans limite (`BrowserPipe.cs:99`) | FAIT |
| NEW-09 | L'analyse anticipée (survol d'une vidéo) n'utilise jamais les cookies du navigateur | IDM-REA les passe aussi en arrière-plan (`DownloadService.cs`, GetAnalysis) | FAIT |
| NEW-10 | Le canal local exige une preuve mutuelle (secret local + HMAC) ; Linux : socket 0700 et uid du pair vérifié | ADR-0006 | FAIT |
| NEW-11 | Outils installés depuis des versions épinglées (SHA-256 intégrés) ; jamais `yt-dlp -U` | ADR-0007 | FAIT |
| NEW-12 | Archives d'outils extraites sans traversée de chemin, avec limites de taille et d'entrées | ADR-0007 | FAIT |
| NEW-13 | Le service worker n'accepte que les messages de sa propre extension, venant d'un onglet http(s) | documentation Chrome | FAIT |
| NEW-14 | Les journaux ne contiennent ni cookies, ni Authorization, ni paramètres d'URL | P11 | FAIT |
| NEW-15 | L'espace disque est vérifié avant la préallocation : échec immédiat et clair si insuffisant | amélioration | FAIT |
| NEW-16 | Un fichier téléchargé n'est jamais rendu exécutable ; ouvrir un exécutable demande une confirmation | amélioration | FAIT |
| NEW-17 | La base d'état survit à un arrêt brutal ; une base abîmée est mise de côté et signalée, jamais écrasée en silence | ADR-0003 | FAIT |
| NEW-18 | Une entrée illisible (URL invalide, champ inattendu) est ignorée et signalée sans bloquer le démarrage | `JsonStore.cs:142` lève une exception | FAIT |
| NEW-19 | Aucun port réseau entrant n'est ouvert par l'application | ADR-0009 | FAIT |
| NEW-20 | Les mises à jour de l'application sont signées et refusées sinon | ADR-0012 | A FAIRE |
| NEW-21 | Les liens magnet et fichiers .torrent restent au navigateur | ADR-0009 | FAIT |
| NEW-22 | Toute requête de l'extension qui démarre un téléchargement affiche une fenêtre de confirmation (le transfert peut commencer avant, comme IDM) | conservé d'IDM-REA, rendu explicite | FAIT |
| NEW-23 | Toutes les annulations libèrent connexions, fichiers et processus en moins de 5 secondes | ADR-0005 | FAIT |
| NEW-24 | Les connexions d'un téléchargement segmenté sont de vraies connexions TCP distinctes (HTTP/1.1) | ADR-0004 | FAIT |
| NEW-25 | Un fichier terminé supprimé ou déplacé hors de Tresse est repéré ("Fichiers absents") ; la liste se sélectionne en entier ou en partie (cases, Ctrl/Maj+clic, Ctrl+A) pour reprendre, mettre en pause ou retirer d'un coup | demande du propriétaire (2026-12-02) | FAIT |
| NEW-28 | Le départ de la file se programme à une heure choisie (aujourd'hui ou demain, une semaine au plus) : tout ce qui est en pause ou en échec repart alors ; la programmation survit au redémarrage, et une heure manquée pendant que Tresse était fermé est oubliée sans rien lancer | demande du propriétaire (refonte du 2026-12-14), modèle IDM (planificateur) | FAIT |
| NEW-29 | Une nouvelle version publiée est signalée (bandeau de la fenêtre principale, À propos) : liste des versions du dépôt public lue au plus une fois par jour, une minute après le démarrage puis toutes les 24 h, une heure après un échec ; désactivable (`checkUpdates`), versions de test seulement si demandées (`testVersions`) ; rien n'est téléchargé ni installé, la page de la version s'ouvre dans le navigateur (adresse reconstruite depuis un numéro validé) | demande du propriétaire (refonte du 2026-12-14, tâche 26) | FAIT |
| NEW-27 | Une adresse déjà dans la liste n'est pas doublée : Ajouter reprend celle en pause ou en échec et laisse celle en cours, la fenêtre de capture propose "Reprendre celui-ci" ; une adresse déjà téléchargée donne une nouvelle copie, signalée | demande du propriétaire (refonte du 2026-12-14), modèle IDM | FAIT |
| NEW-26 | La liste se sélectionne par groupe (menu "Sélectionner" : tout, aucun, inverser, en cours, en pause, en échec, terminés, fichiers absents) ; clic droit, touche Menu ou Maj+F10 ouvrent les actions sur la sélection ; le nombre de lignes choisies est affiché et annoncé | demande du propriétaire (2026-12-03), modèles PatternFly, Carbon, Gmail, IDM | FAIT |

## 10. Reportés (hors v1)

Toute la classe `TorrentTests.cs` (liens magnet, fichiers .torrent, choix des fichiers, partage, reprise,
faux tracker) : `REPORTE`, voir ADR-0009.
