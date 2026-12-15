# Méthodologie de la réécriture de IDM-REA en Rust (projet Tresse)

Version 1.1 du 2026-11-30 (répartition backend / frontend ajoutée, ADR-0013). Ce document dit QUOI construire, DANS QUEL ORDRE, COMMENT, et COMMENT PROUVER que
c'est juste. Il s'appuie sur :
- `01-recherche.md` : bonnes pratiques et sources ;
- `02-identite.md` et `identite/visual-style.md` : nom, logo, interface ;
- `04-comportements.md` : le contrat de parité (ce que Tresse doit faire) ;
- `05-modele-de-menaces.md` : ce contre quoi Tresse se protège ;
- `06-contrat-backend-frontend.md` : ce que le backend fournit à l'interface ;
- `adr/` : les décisions d'architecture et leurs raisons.

Règle d'or : **rien n'est terminé sans preuve**. Une preuve est une sortie de commande (tests, clippy,
mesure) ou un test automatique nommé d'après un comportement du catalogue, vert sous Windows ET Linux.

Sommaire
1. Cadre (objectif, périmètre, principes)
2. Prérequis bloquants
3. Architecture cible
4. Organisation du travail
5. Plan par phases (0 à 9)
6. Règles de code du projet
7. Sécurité : exigences
8. Performance : budgets et mesures
9. Stratégie de test
10. Intégration et livraison continues
11. Exploitation et support
12. Registre des risques
13. Annexes (listes de contrôle, modèles, consignes pour Claude Code)

---

## 1. Cadre

### 1.1 Objectif
Tresse v1 = toutes les fonctionnalités d'IDM-REA 1.1.0, sauf les torrents, sur :
- Windows 11 x64, et Windows 10 22H2 x64 au mieux (Windows 10 n'a plus de mises à jour de sécurité
  gratuites depuis octobre 2025) ;
- Linux x64 : Arch / Omarchy (Hyprland, Wayland) en priorité, puis Ubuntu LTS, Debian stable, Fedora ;
  sessions Wayland et X11.

Plus : les corrections relevées dans l'analyse d'IDM-REA, et les exigences de sécurité nouvelles
(`04-comportements.md`, section 9).

### 1.2 Hors périmètre de la v1
| Sujet | Pourquoi | Quand |
|---|---|---|
| Torrents (magnet, .torrent) | Décision du propriétaire du 2026-11-30 (ADR-0009) | Après la v1, nouvelle ADR |
| Firefox | Manifeste natif différent | v1.1 |
| macOS, ARM64 | Non demandés | À évaluer après la v1 |
| Planificateur (plages horaires, extinction) | Prochaine étape d'IDM-REA, non encore codée | v1.2 |
| Services en ligne (comptes, synchronisation) | Aucun besoin | - |

Conséquence importante : Tresse n'a pas de back-end. Les règles du CLAUDE.md global propres aux projets
web (Supabase, keep-alive, RLS, 2FA d'administration) ne s'appliquent pas. Si un service en ligne est un
jour ajouté, il fera l'objet d'une ADR et appliquera ces règles en entier.

### 1.3 Principes non négociables
| N | Principe | Comment il est contrôlé |
|---|---|---|
| P1 | Correction et sécurité, puis clarté, puis performance, puis concision | Revue de chaque PR |
| P2 | La parité est prouvée par des tests nommés d'après le catalogue | `cargo xtask behaviors` en CI |
| P3 | Aucune donnée externe ne provoque de panic | Lints `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` ; fuzzing |
| P4 | Tout ce qui vient de l'extérieur est borné (taille, nombre, durée) | Revue ; tests de dépassement |
| P5 | Toute tâche est annulable, toute attente a un délai | Revue ; test d'arrêt (NEW-23) |
| P6 | Pas de `unsafe` (`forbid`), sauf dans `tresse-sys` après une ADR acceptée par le propriétaire | Compilateur |
| P7 | Aucune écriture non atomique là où une coupure peut corrompre | Tests de coupure simulée |
| P8 | La progression enregistrée ne dépasse jamais les données synchronisées sur le disque | NEW-04 |
| P9 | Moindre privilège : capacités Tauri minimales, aucun port entrant, canal local limité à l'utilisateur | Revue des capacités ; NEW-10, NEW-19 |
| P10 | Aucune dépendance sans justification écrite et vérification (nom exact, âge > 72 h, licence, mainteneurs) | Hook `rust-guard`, `cargo deny`, revue |
| P11 | Aucun secret dans les journaux ni sur le disque en clair | NEW-01, NEW-14 |
| P12 | Les textes de l'interface sont en français relu, et une erreur dit quoi faire | Revue ; catalogue des messages dans `tresse-core` |

### 1.4 Répartition du travail (décision du 2026-11-30, ADR-0013)

| Partie | Responsable | Contenu |
|---|---|---|
| Backend | Propriétaire du dépôt, avec Claude Code | `tresse-core`, `tresse-api` (contrat), `tresse-engine`, `tresse-store`, `tresse-media`, `tresse-ipc`, `tresse-sys`, `tresse-service`, `tresse-host`, `tresse-cli`, `xtask`, CI du backend |
| Frontend | Auteur d'IDM-REA | Interface (technologie à son choix, Tauri 2 + SvelteKit proposé : ADR-0002), fenêtres, accessibilité, thèmes, tests de l'interface |
| Extension de navigateur | Backend par défaut (liée au protocole natif), à confirmer avec le frontend | `extension/` |
| Contrat | Les deux | `tresse-api` + `06-contrat-backend-frontend.md` : toute rupture relue par les deux côtés |
| Empaquetage (phase 9) | Les deux | Le backend fournit les binaires, le frontend l'application graphique |

Le backend avance sans attendre l'interface (CLI, tests d'intégration) ; l'interface avance sans
attendre le moteur (exemples JSON du contrat, puis mode simulation T3.8).

---

## 2. Prérequis bloquants (avant la phase 0)

Chaque case doit être cochée avant d'écrire la première ligne de Tresse.

| Fait | Qui | Prérequis |
|---|---|---|
| [x] | Propriétaire | Droits sur le code d'origine : projet personnel, IDM-REA appartient à l'ami du propriétaire, qui co-développe Tresse (ADR-0011, 2026-11-30) |
| [x] | Propriétaire | Licence : aucune licence publique tant que le projet reste personnel (ADR-0011) |
| [x] | Propriétaire | Nom (Tresse) et logo (piste C) validés le 2026-11-30 |
| [ ] | Propriétaire | Recherche de marque INPI / EUIPO (classes 9 et 42) et noms de domaine : reportée |
| [ ] | Propriétaire | Créer le dépôt GitHub, activer la 2FA du compte, protéger `main` (PR obligatoire, CI verte exigée, pas de force-push), signer les commits (clé SSH de signature) |
| [ ] | Propriétaire | Une machine Windows 11 de test (physique ou VM) ; idéalement Windows 10 22H2 aussi |
| [ ] | Propriétaire + Claude | Poste Linux : Rust (rustup), dépendances de Tauri pour Arch (WebKitGTK 4.1, base-devel, librsvg, appindicator : liste exacte sur la page "Prerequisites" de Tauri), Node LTS, Deno |
| [ ] | Propriétaire | Poste Windows : Rust (MSVC), Visual Studio Build Tools (C++), WebView2 (présent sur Windows 11), Node LTS |
| [ ] | Claude | Vérifier sur crates.io et npm les versions exactes au jour du démarrage (aucune publiée depuis moins de 72 h), et les noter dans `docs/versions.md` |

---

## 3. Architecture cible

### 3.1 Vue d'ensemble

```
             Navigateur (Chrome, Edge, Brave, Chromium, Vivaldi)
             |-- script de contenu (bouton vidéo, liens, titre de page)
             `-- service worker (capture, menus, flux repérés)
                     | messagerie native (stdin/stdout, longueur + JSON)
                     v
             tresse-host  (binaire minuscule, lancé par le navigateur)
                     | canal local : socket Unix / tube nommé + poignée de main HMAC
                     v
 +-------------------------------- tresse (application Tauri) ------------------------------+
 |  Interface SvelteKit (WebView)  <-- commandes Tauri + Channel (progression) -->  Rust    |
 |                                                                                          |
 |  tresse-service : acteurs Queue, Store, Tools, Analyses, IpcServer                       |
 |     |-- tresse-engine : HTTP multi-connexions, écrivain disque, limiteur                 |
 |     |-- tresse-media  : yt-dlp / Deno / ffmpeg (processus, progression, analyse)         |
 |     |-- tresse-store  : SQLite (WAL), migrations, import IDM-REA                         |
 |     |-- tresse-sys    : chemins, registre, manifestes, Mark-of-the-Web, espace disque    |
 |     `-- tresse-core   : domaine pur (types, états, règles, messages)                     |
 +------------------------------------------------------------------------------------------+
        |                                   |
        v                                   v
  Serveurs HTTP(S)                 Outils externes vérifiés (yt-dlp, Deno, ffmpeg)

 tresse-cli : la même API (tresse-service) en ligne de commande
```

### 3.2 Arborescence du dépôt

```
tresse/
|-- Cargo.toml                 workspace (lints, profils, dépendances communes)
|-- Cargo.lock                 commité
|-- rust-toolchain.toml        version de Rust épinglée
|-- rustfmt.toml  clippy.toml  deny.toml
|-- crates/
|   |-- tresse-core/
|   |-- tresse-api/            contrat backend / frontend (types échangés, ADR-0013)
|   |-- tresse-engine/
|   |-- tresse-store/
|   |-- tresse-media/
|   |-- tresse-ipc/
|   |-- tresse-sys/
|   |-- tresse-service/
|   `-- tresse-testkit/        faux serveur HTTP, faux yt-dlp, outils de test (dev-dependency seulement)
|-- apps/
|   |-- tresse-desktop/        FRONTEND (responsable : auteur d'IDM-REA), technologie à son choix
|   |   |-- src-tauri/         si Tauri : commandes minces qui appellent tresse-service
|   |   `-- ui/                si SvelteKit : TypeScript + Tailwind
|   |-- tresse-host/
|   `-- tresse-cli/
|-- extension/                 TypeScript (src/, tests/, dist/ ignoré)
|-- fuzz/                      cibles cargo-fuzz (hors workspace)
|-- xtask/                     automatisation (contrôles, versions, empaquetage)
|-- tools.toml                 versions et empreintes des outils externes (ADR-0007)
|-- docs/                      méthodologie, ADR, catalogue, menaces, identité, perf, versions, credits
`-- .github/workflows/         ci.yml, release.yml, tools-update.yml
```

### 3.3 Règles de dépendance entre crates

```
tresse-core  <-  tresse-engine  <-  tresse-media
     ^               ^                   ^
     |               |                   |
tresse-store     tresse-sys          tresse-service  <-  apps/tresse-desktop, apps/tresse-cli
tresse-ipc (indépendante)  <-  apps/tresse-host, tresse-service, apps/tresse-desktop, xtask (types)
tresse-api (indépendante)  <-  tresse-service, apps/tresse-cli, apps/tresse-desktop
```

- `tresse-api` : types du contrat seulement (serde, export TypeScript) ; aucune dépendance interne.

- `tresse-core` : aucune dépendance d'I/O (ni Tokio, ni reqwest, ni rusqlite, ni std::fs dans le code non
  test). Vérifié par `cargo xtask check-layers` (lecture de `cargo metadata`) et par un test qui
  recherche `std::fs` / `tokio` dans les sources de core.
- `apps/tresse-host` : dépend de `tresse-ipc` seulement (et de serde_json). Pas de Tokio : un fil, des
  lectures bloquantes bornées, une sortie rapide.
- Toute nouvelle arête du graphe passe par une ADR.

### 3.4 Modèle de domaine (tresse-core)

Types principaux (newtypes et énumérations ; constructeurs qui valident ; champs privés) :

| Type | Invariant garanti par construction |
|---|---|
| `DownloadId(Uuid)` | Unique, jamais réutilisé |
| `HttpUrl` | Adresse absolue http ou https, longueur <= 32 Kio (reçue et normalisée), sans caractères de contrôle, de direction ni d'espacement ; forme normalisée WHATWG (crate `url`) |
| `FileName` | Nom valide à la fois sous Windows et Linux (voir 6.6), NFC, sans contrôles ni caractères de direction, <= 200 caractères ET <= 240 octets UTF-8 (Linux : 255 octets par nom, marge pour ` (999)` et `.part`) |
| `SaveDir` | Chemin absolu, sans composant `..` ni octet nul, <= 4096 octets |
| `ByteCount(u64)` | Toujours positif ; opérations vérifiées (`checked_add`) |
| `ByteRange { start, end_inclusive }` | `start <= end_inclusive < u64::MAX` (la taille tient dans un `u64`) |
| `Segment` | `start`, `end` (inclusif, peut diminuer lors d'un découpage), `downloaded <= len` |
| `SegmentPlan` | Les segments forment une partition exacte de `[0, total)` : aucun trou, aucun chevauchement ; 4096 segments au plus |
| `ConnectionCount` | 1 à 16 (défaut 8) |
| `SpeedLimit` | Sans limite, ou un nombre non nul d'octets par seconde (0 dans les réglages = sans limite) |
| `Category` | Vidéos, Musique, Documents, Archives, Programmes, Images, Autres |
| `DownloadKind` | `File`, `Media(MediaOptions)` ; `#[non_exhaustive]` (torrents plus tard) |
| `ErrorKind` | Connection, Timeout, Server, Busy, Forbidden, NotFound, Disk, Content, Cancelled |
| `Failure { kind, message_fr, server_detail }` | Message destiné à l'utilisateur, sans détail interne |
| `RetryPolicy` | Délais 5 s, 10 s, 20 s, 40 s, 60 s plafond ; tentatives consécutives SANS progrès (défaut 20) |
| `Settings` | Validés et normalisés à la lecture (SET-01) |

### 3.5 Machine à états d'un téléchargement

```
              confirmer                     place libre
  EnAttenteDeConfirmation ----------> EnFile -----------> Connexion ---> Téléchargement
        |  (le transfert peut              ^   ^               |              |    |
        |   déjà tourner)                  |   |  erreur        |  erreur      |    | fin
        | annuler                          |   |  passagère     v  passagère   |    v
        v                                  |   +----------- NouvelleTentative(at)  Terminé
     Supprimé                              |                    |
                                     reprendre      erreur définitive / tentatives épuisées
                                           |                    v
                                        EnPause <---- pause --- Échec(kind)
```

Transitions autorisées (toute autre est un bug, refusé avec `TransitionError`) :

| Depuis | Événement | Vers |
|---|---|---|
| EnAttenteDeConfirmation | Confirmer | état courant du transfert (EnFile, Téléchargement, Terminé...) |
| EnAttenteDeConfirmation | Annuler | Supprimé (fichiers partiels effacés : REL-09) |
| EnFile | PlaceLibre | Connexion |
| Connexion | SondeReussie | Téléchargement |
| Connexion, Téléchargement | ErreurPassagère (tentatives restantes) | NouvelleTentative(at) |
| Connexion, Téléchargement | ErreurDéfinitive ou tentatives épuisées | Échec |
| NouvelleTentative | Heure atteinte | EnFile |
| Téléchargement | TousSegmentsComplets + renommage réussi | Terminé |
| EnFile, Connexion, Téléchargement, NouvelleTentative | Pause | EnPause (REL-07 : la tentative planifiée est annulée) |
| EnPause, Échec, NouvelleTentative | Démarrer | EnFile |

Invariants vérifiés par tests de propriétés (suites aléatoires d'événements) :
- Terminé => le fichier final existe, aucun `.part`, tous les segments complets.
- Téléchargement => exactement une tâche active pour cet identifiant.
- Au redémarrage, Connexion, Téléchargement, EnFile et NouvelleTentative deviennent EnPause.
- La progression ne recule jamais, sauf redémarrage complet explicite (serveur sans reprise).

### 3.6 Concurrence (ADR-0005)

| Acteur / tâche | Possède | Reçoit | Canal (borne) |
|---|---|---|---|
| `Queue` | liste, états, file | commandes de l'interface, de l'IPC, de la CLI | mpsc 256 |
| `DownloadTask` (une par actif) | connexions + écrivain | annulation | - |
| `Worker` (une par connexion) | une requête HTTP | segments à télécharger | - |
| `Writer` (un par actif, fil bloquant) | descripteur de fichier | blocs `(position, Bytes)` | mpsc 8 blocs par connexion |
| `Store` (fil dédié) | connexion SQLite | écritures, lectures | mpsc 1 024 |
| `Tools` | installation des outils | demandes d'installation | mpsc 16 |
| `Analyses` | cache des analyses vidéo (64 entrées, 10 min) | demandes d'analyse | mpsc 64 |
| `IpcServer` | socket / tube | connexions locales | - |
| `Progress` | instantanés | ticks 10 Hz | watch |

Annulation : un `CancellationToken` racine, des enfants par sous-système et par téléchargement. Toutes
les tâches passent par un `TaskTracker`.

Ordre d'arrêt (délai global 5 s) :
1. Fermer l'IPC (plus de nouvelles demandes).
2. Annuler les téléchargements (les connexions s'arrêtent, les écrivains vident leur file).
3. Chaque écrivain : `sync_data`, puis dernier enregistrement de progression.
4. `Store` : dernière transaction, `PRAGMA wal_checkpoint(TRUNCATE)`, fermeture.
5. Journal : vidage, fermeture.

### 3.7 Déroulé d'un téléchargement de fichier

1. `Queue` reçoit `Add { url, dossier?, nom?, en-têtes, confirmé? }` -> validation des types -> état
   EnFile (ou EnAttenteDeConfirmation) -> enregistrement -> événement pour l'interface.
2. Place libre -> `DownloadTask` démarre.
3. Sonde : GET `Range: bytes=0-0` -> taille, plages acceptées, ETag, Last-Modified, nom (Content-Disposition
   puis URL), type (page web ?).
4. Plan des segments (pur, `tresse-core`) ; vérification de l'espace disque ; préallocation du `.part`.
5. N connexions (HTTP/1.1, une connexion TCP chacune) ; chaque bloc reçu va à l'écrivain (canal borné).
6. L'écrivain écrit à la bonne position, regroupe les blocs contigus, et toutes les 2 s ou 256 Mio (64 Mio
   jusqu'au 2026-12-15, voir `docs/perf.md`) :
   `sync_data` PUIS envoi de l'état des segments au `Store` (P8).
7. Connexion libre -> découpage dynamique du segment actif le plus long (ENG-06).
8. Fin : tous les segments complets -> `set_len` -> `sync_all` -> réservation du nom final
   (`create_new`) -> renommage du `.part` -> Mark-of-the-Web -> état Terminé -> événement.

### 3.8 Emplacements sur le disque

Tels qu'implémentés (chemins de Tauri `app_data_dir` / `app_local_data_dir`, identifiant
`app.tresse.desktop` ; relu le 2026-12-01, le tableau d'origine prévoyait `Tresse` et
`$XDG_STATE_HOME`) :

| Donnée | Windows | Linux |
|---|---|---|
| Base d'état (`tresse.db`), secret du canal | `%APPDATA%\app.tresse.desktop\` | `$XDG_DATA_HOME/app.tresse.desktop/` (souvent `~/.local/share/...`) |
| Outils vidéo | `%LOCALAPPDATA%\app.tresse.desktop\outils\` | `~/.local/share/app.tresse.desktop/outils/` |
| Journaux | `%LOCALAPPDATA%\app.tresse.desktop\journaux\` | `~/.local/share/app.tresse.desktop/journaux/` |
| Fichiers en cours (ADR-0017) | `%LOCALAPPDATA%\app.tresse.desktop\temp\` | `~/.local/share/app.tresse.desktop/temp/` |
| Socket du canal local | tube nommé `\\.\pipe\tresse-<empreinte du dossier de données>` | `$XDG_RUNTIME_DIR/tresse/canal.sock` (sinon dans le dossier de données) |
| Téléchargements | `Téléchargements\Tresse\<catégorie>` | dossier de téléchargement XDG + `/Tresse/<catégorie>` |
| Manifeste de l'hôte natif | `<dossier de données>\app.tresse.hote.json` + clés HKCU par navigateur | `~/.config/google-chrome/NativeMessagingHosts/`, `~/.config/chromium/...`, `~/.config/BraveSoftware/Brave-Browser/...`, `~/.config/microsoft-edge/...`, `~/.config/vivaldi/...` |
| Démarrage avec le système | valeur `Tresse` de `HKCU\...\CurrentVersion\Run` | `~/.config/autostart/tresse.desktop` |

Installation portable (repère `tresse-portable.txt` à côté du programme) ou `TRESSE_DATA_DIR` : base,
secret, outils et journaux dans un seul dossier (`donnees\` à côté du programme).

Les noms des sous-dossiers de catégories restent ceux d'IDM-REA (Vidéos, Musique, Documents, Archives,
Programmes, Images, Autres). L'import propose de garder l'ancien dossier `REAIDM` ou de passer à
`Tresse`.

### 3.9 Protocole navigateur v1

- Trame de messagerie native : longueur (u32, petit-boutiste) + JSON UTF-8 (BRW-03, BRW-04).
- Champ `version` (entier) dans chaque message ; l'application refuse une version inconnue avec un message
  clair ("Mettez à jour l'extension").
- Types de requêtes : `ping`, `download`, `media`, `prepare`, `links`, `activate`. (`torrent` retiré en v1.)
- Champs : `url`, `referrer`, `pageTitle`, `fileName`, `mime`, `size`, `cookies`, `userAgent`, `links[]`.
  Chaque champ a une longueur maximale (URL 32 Kio, titre 1 Kio, cookies 16 Kio, 5 000 liens).
- Réponse : `{ ok, running?, error? }`, toujours < 1 Mio.
- Les types de messages sont générés depuis `tresse-ipc` (ts-rs) pour l'extension.

---

## 4. Organisation du travail

### 4.1 Boucle de travail pour chaque tâche
1. Lire le comportement visé dans le catalogue, l'ADR concernée et le code voisin.
2. Écrire d'abord le test qui échoue (nommé `<id>_<description>`).
3. Implémenter le minimum qui le fait passer, en respectant la section 6.
4. `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
   `cargo nextest run --workspace` (ou `cargo test`) : sortie conservée dans la PR.
5. Si la tâche touche une frontière (réseau, fichiers, processus, IPC, interface, dépendances) : passer
   la liste du skill `security-check` correspondante, mettre à jour `05-modele-de-menaces.md`.
6. Mettre à jour le statut dans `04-comportements.md`, et une ADR si une décision a été prise.
7. Commit (message en français, ASCII sauf lettres accentuées), PR, revue (`/code-review`), CI verte sur
   Windows et Linux, fusion.

### 4.2 Définition de "terminé"

Tâche :
- [ ] Test(s) du comportement verts sur les deux systèmes en CI.
- [ ] Clippy sans avertissement, format respecté, aucun `#[allow]` (seulement `#[expect(..., reason)]`).
- [ ] Entrées externes bornées, erreurs typées, aucun `unwrap` hors tests.
- [ ] Documentation `///` des éléments publics et `//!` des modules modifiés.
- [ ] Catalogue et ADR à jour.

Phase : toutes les tâches terminées + critères de sortie de la phase (section 5) + démonstration filmée
ou captures (skill `site-video` si une démo est publiée) + revue de sécurité de la phase.

Version : section 13.3 (liste de publication).

### 4.3 Git
- Développement sur `main` par petites branches (`feat/...`, `fix/...`, `docs/...`), une PR par
  comportement ou petit groupe cohérent, fusion par "squash".
- Messages : sujet court à l'impératif en français ("Moteur : reprise avec If-Range"), corps qui dit
  pourquoi ; ASCII sauf lettres accentuées.
- Tags `vX.Y.Z` posés par la CI de publication seulement.

### 4.4 Revue d'une PR (liste à cocher dans le modèle de PR)
- [ ] Le comportement visé et son test sont cités.
- [ ] Chaque ligne modifiée se rattache à la demande (pas de nettoyage voisin).
- [ ] Bornes, délais, annulation : présents là où des données externes entrent.
- [ ] Erreurs : typées, propagées, message utilisateur en français, rien d'interne vers l'interface.
- [ ] Journaux : champs structurés, aucune URL complète, aucun en-tête sensible.
- [ ] Nouvelle dépendance : justifiée (une ligne), vérifiée, `cargo deny` vert.
- [ ] Code `unsafe` : aucun (ou ADR acceptée et commentaires `// SAFETY:`).
- [ ] Interface : aucun `{@html}` / `innerHTML`, capacités inchangées ou justifiées.

### 4.5 Travailler avec Claude Code
- Skills à charger selon la tâche : `rust-stack` (tout code Rust), `code-craft` (conception, revue),
  `security-check` (fin de phase, frontières), `visuals` (icônes, figures), `site-video` (démos),
  `project-dossier` (dossier de fin de projet).
- Hooks du propriétaire : `rust-fmt`, `rust-guard` (dépendances récentes ou inconnues, `allow` sans
  raison, `unsafe` sans `SAFETY`), `rust-gate` (fmt, clippy, tests en bac à sable). Ne jamais les
  contourner.
- `.claude/settings.json` du projet : copier le modèle de bac à sable de `rust-stack` (réseau limité à
  crates.io, GitHub, npm).
- `CLAUDE.md` du projet : rôle de chaque crate, commandes, règles de ce document, "torrents hors
  périmètre", liste des figures déjà utilisées (anneaux borroméens, diagramme de tresse).
- Une session = une tâche du plan. Consigne type : annexe 13.5.

### 4.6 Documentation vivante (`docs/`)
| Fichier | Mis à jour quand |
|---|---|
| `03-methodologie.md` (ce document) | changement de plan ou de règle |
| `adr/NNNN-*.md` | chaque décision structurante |
| `04-comportements.md` | chaque comportement commencé ou terminé |
| `05-modele-de-menaces.md` | chaque nouvelle frontière ou parade |
| `06-contrat-backend-frontend.md` | chaque changement du contrat (avec `tresse-api`) |
| `perf.md` | chaque mesure de banc (date, machine, version, résultats) |
| `versions.md` | chaque mise à jour de dépendance importante |
| `credits.md` | chaque ressource tierce (polices, icônes, outils) avec sa licence |
| `CHANGELOG.md` | chaque PR visible par l'utilisateur |

---

## 5. Plan par phases

Ordre pensé pour que chaque phase s'appuie sur une base déjà testée : d'abord le domaine pur, puis le
moteur (la valeur du produit), puis la file, le navigateur, les vidéos, et seulement ensuite
l'interface. La ligne de commande permet d'utiliser et de tester Tresse dès la phase 2, sans
interface.

Tailles indicatives : S (quelques jours), M (une à deux semaines), L (deux à quatre semaines), pour une
personne aidée de Claude Code.

| Phase | Contenu | Taille | Dépend de | Responsable |
|---|---|---|---|---|
| 0 | Fondations : dépôt, outils, CI, docs | S | prérequis | backend |
| 1 | Domaine, réglages, persistance, contrat v0 | M | 0 | backend |
| 2 | Moteur HTTP | L | 1 | backend |
| 3 | Service, file d'attente, mode simulation | M | 2 | backend |
| 4 | Navigateur : IPC, hôte natif, extension | M | 3 | backend |
| 5 | Vidéos (yt-dlp) | M | 3 | backend |
| 6 | Interface | L | contrat v0 (puis 3, 4 et 5 pour les vraies données) | frontend |
| 7 | Intégration système | S | 3 (backend), 6 (frontend) | les deux |
| 8 | Durcissement | M | 2 à 7 | les deux |
| 9 | Empaquetage, publication | M | 8 | les deux |

La phase 6 commence dès que le contrat v0 existe (exemples JSON, puis types générés en T1.8) : elle se
déroule en parallèle des phases 2 à 5.

### Phase 0 : fondations

État au 2026-11-30 : dépôt `tresse` créé (workspace, crates vides documentées, `xtask` avec
`check-layers`, `behaviors` et `ci`, CI Linux + Windows, bac à sable Claude, documentation).
Restent : création du dépôt GitHub et premier envoi (identifiants du propriétaire).

Objectif : un dépôt où chaque contrôle tourne déjà, sur les deux systèmes, avant toute fonctionnalité.

Tâches :
- T0.1 Créer `tresse/` avec : `LICENSE*` (ADR-0011), `README.md`, `.gitignore` (target, node_modules,
  dist, `.env`), `.editorconfig`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml` (copiés
  des modèles de `rust-stack`, puis adaptés : retirer axum/sqlx/utoipa, garder les lints et profils).
- T0.2 Squelette des crates (section 3.2) : `//!` de module qui dit le rôle et les invariants, un test
  de fumée chacune. Profil `release` : `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`,
  `panic = "unwind"` (on veut pouvoir journaliser un panic et fermer proprement).
- T0.3 `xtask` : `check-layers` (graphe de dépendances), `behaviors` (catalogue vs noms de tests),
  `ci` (lance localement tout ce que fait la CI).
- T0.4 CI GitHub Actions (section 10) : matrice `ubuntu-24.04` et `windows-2025`, actions épinglées par
  SHA, `permissions: contents: read`, délais, annulation des exécutions dépassées.
- T0.5 `.claude/settings.json` (bac à sable), `CLAUDE.md` du projet.
- T0.6 Copier dans `docs/` : ce document, les ADR, le catalogue, le modèle de menaces, la bible de style,
  les logos ; créer `perf.md`, `versions.md`, `credits.md`, `CHANGELOG.md`.
- T0.7 Après validation du nom : Design System (artifact) à partir de `visual-style.md`.

Critères de sortie :
- [ ] CI verte sur les deux systèmes avec le squelette.
- [ ] `cargo deny check` et `cargo audit` verts.
- [ ] `cargo xtask behaviors` affiche les 134 comportements du catalogue (110 de parité dont 2 MODIFIE,
  24 nouveaux), tous "A FAIRE" ou "MODIFIE".
- [ ] Première PR fusionnée après revue.

### Phase 1 : domaine, réglages, persistance

Objectif : un coeur pur, entièrement testé, et un stockage qui survit à tout.

Tâches :
- T1.1 Types de 3.4 avec constructeurs validants ; tests de cas limites (vide, maximum, Unicode, noms
  réservés, longueurs).
  État (2026-11-30) : fait dans `tresse-core` (`DownloadId`, `HttpUrl`, `FileName` en validation seule,
  `SaveDir`, `ByteCount`, `ByteRange`, `Segment`, `SegmentPlan`, `ConnectionCount`, `SpeedLimit`,
  `Category`, `DownloadKind`, `ErrorKind`, `Failure`, erreur unique `CoreError`) ; 46 tests dont 4 de
  propriétés. `RetryPolicy` passe en T1.4 (reprises), `Settings` en T1.5.
- T1.2 `FileName::sanitize` (6.6) ; propriétés : idempotent, résultat valide sur les deux systèmes, jamais
  vide, jamais de séparateur ; fuzz `file_name`.
  État (2026-11-30) : fait (tableau de 20 cas, troncature, 3 propriétés ; cible `fuzz/fuzz_targets/
  file_name.rs`). Les contrôles sont retirés AVANT la mise en NFC : retirer un caractère peut rapprocher
  deux caractères qui se composent.
- T1.3 Machine à états (3.5) : table de transitions, tests de chaque ligne, propriétés sur des suites
  aléatoires d'événements.
  État (2026-11-30) : fait (`tresse-core::state` : `DownloadState::apply`, `after_restart`, `is_final` ;
  chaque ligne testée, toute autre combinaison refusée par `CoreError::InvalidTransition`, suites
  aléatoires de 200 événements). La décision "tentatives restantes" vient de `RetryPolicy` (T1.4) :
  l'événement porte déjà le choix (`RetryLater(at)` ou `GiveUp(kind)`).
- T1.4 Politiques pures : classement des erreurs (ERR-01, ERR-02), reprises (ERR-03, ERR-04), catégories
  et rangement (REL-13 à REL-19, MED-19), plan de segments et découpage dynamique (tests de propriétés :
  partition exacte, aucune perte d'octets après N découpages aléatoires).
  État (2026-11-30) : fait. `ErrorKind::from_http_status`, `ObservedError` (le moteur traduit ses
  erreurs, le domaine les classe), `RetryPolicy` (5 s doublés jusqu'à 60 s, 20 échecs sans progrès,
  seconde chance pour un 403), `Category::from_extension` (listes d'IDM-REA), `save_dir_for` et
  `category_from_names`, `SegmentPlan::initial` (tranches de 1 Mio, une par connexion), `split` et
  `largest_splittable` (moitié du reste, 2 x 512 Kio au moins). `ErrorKind::Media` ajouté (yt-dlp,
  comme IDM-REA) ; le contrat l'ajoutera en phase 5. REL-18 (création des dossiers) et REL-19 (dossier
  gardé après redémarrage) se vérifient avec le moteur et la base.
- T1.5 Réglages : modèle, valeurs par défaut d'IDM-REA, normalisation (SET-01), validation, version de
  schéma.
  État (2026-11-30) : fait (`tresse-core::settings` : `Settings::defaults`, `normalize` tolérante qui
  signale les champs corrigés, `validate` stricte qui nomme les champs refusés avec leur nom du contrat,
  `SCHEMA_VERSION = 1`). Le domaine ne lit pas le disque : l'existence des dossiers et le dossier
  Téléchargements lui sont passés (`Machine`). Bornes du contrat : 1 à 10 téléchargements simultanés
  (IDM-REA : 20), 1 à 16 connexions (IDM-REA : 32) ; un import plus large est ramené aux défauts.
- T1.6 `tresse-store` : schéma v1 (tables `downloads`, `segments`, `media_options`, `settings`, `meta`),
  PRAGMA de l'ADR-0003, acteur sur fil dédié, regroupement des écritures, `quick_check` au démarrage,
  mise de côté d'une base abîmée (NEW-17), lecture tolérante (NEW-18).
  État (2026-11-30) : fait. Schéma v1 en tables `STRICT`, migrations par `user_version` (une base plus
  récente est refusée sans être touchée), acteur `tresse-base` (file bornée de 256 commandes, réponses
  par `oneshot`, `close` asynchrone), progressions regroupées au plus une fois par seconde et numérotées
  (une sauvegarde complète ne ressuscite jamais une progression plus ancienne), base abîmée renommée
  `<nom>.abimee-<ms>` avec ses fichiers WAL, ligne illisible ignorée et signalée, segments illisibles
  réparés (reprise depuis le début). 13 tests. NEW-17 reste EN COURS : l'arrêt brutal sera éprouvé en
  T8.6 (fait le 2026-12-01 : arrêts répétés de la file réelle, voir la phase 8).
- T1.7 Import d'IDM-REA : lecture bornée (50 Mio au plus) de `downloads.json` et `settings.json`, états
  actifs -> EnPause, fichiers partiels retrouvés, cookies NON importés, `torrents.json` ignoré et
  signalé ; fixtures écrites à partir du format de `JsonStore.cs`.
  État (2026-12-01) : fait (`tresse_store::import_idm_rea`, lecture seule, entrée par entrée ; actifs en
  pause comme IDM-REA au redémarrage ; fichier partiel absent : même découpage repris depuis le début ;
  noms corrigés par `FileName::sanitize` ; `Referer` gardé comme page d'origine ; `SortRoot` gardé pour
  un téléchargement pas encore rangé (REL-19) ; réglages convertis, ceux des torrents ignorés). 5 tests
  sur des données au format de `JsonStore.cs`.
- T1.8 Contrat v0 dans `tresse-api` : types de `06-contrat-backend-frontend.md` (serde camelCase),
  export TypeScript (ts-rs, `u64` exportés en `number`), tests de sérialisation des exemples JSON du
  contrat, contrôle CI "types générés à jour" ; remise au responsable du frontend.
  État (2026-11-30) : fait (types et constante `API_VERSION` générés, 6 tests du contrat, contrôle CI).

Critères de sortie :
- [x] SET-01, ERR-01 à ERR-04, REL-13 à REL-19 (partie règles), MED-19, NEW-17, NEW-18 verts
  (2026-12-01 ; REL-18 : la création des dossiers et NEW-17 : l'arrêt brutal restent à éprouver avec le
  moteur et en T8.6).
- [x] Couverture de `tresse-core` >= 90 % des lignes : 97 % (cargo-llvm-cov 0.9.2, 2026-12-01) ;
  `tresse-store` : 92 %.
- [x] Fuzz `file_name` : 1 heure sans plantage (3 250 341 exécutions, 2026-12-01) ; corpus réduit
  commité (`fuzz/corpus/file_name`).

### Phase 2 : moteur HTTP

Objectif : télécharger plus vite et plus sûrement qu'IDM-REA, prouvé par des tests de fautes et des
mesures.

Tâches :
- T2.0 `tresse-testkit` : faux serveur HTTP (hyper 1, sur 127.0.0.1, port libre) programmable :
  plages oui/non, taille connue ou non, ETag / Last-Modified, Content-Disposition, redirections (même
  site, autre site, autre port, https -> http avec un certificat de test), coupure après N octets,
  silence, débit lent, 429 / 503 avec Retry-After, plage ignorée (200), Content-Range faux, limite de
  connexions simultanées, contenu qui change en cours de route, en-têtes énormes, boucle de redirections,
  page HTML d'erreur, fichier vide. Compteur de connexions TCP acceptées.
- T2.1 Client (ADR-0004) : `http1_only`, aucune redirection automatique, aucune décompression, délais,
  User-Agent, proxy du système + proxy manuel, TLS toujours vérifié.
- T2.2 Redirections et en-têtes sensibles (BRW-01, BRW-02, NEW-02) ; 10 sauts au plus ; http/https seuls.
- T2.3 Sonde (ENG-08 à ENG-10, REL-03) et analyseur Content-Disposition maison (RFC 6266 : `filename*`
  prioritaire, décodage RFC 8187, dernier segment du chemin) ; fuzz `content_disposition`.
- T2.4 Connexions : requête de plage + `If-Range` (NEW-03), vérification 206 + début de plage, délai par
  lecture 30 s, reprises par segment (8 échecs consécutifs sans progrès), une connexion refusée abandonne
  seule (REL-01).
- T2.5 Écrivain (3.7) : écritures positionnelles, regroupement, `sync_data` avant validation (NEW-04),
  disque plein classé `Disk` et jamais réessayé en boucle (ERR-02).
- T2.6 Espace disque vérifié avant préallocation (NEW-15) ; préallocation (`set_len`, et réservation
  des blocs sous Linux si mesurée utile).
- T2.7 Fin : réservation exclusive du nom (NEW-05), renommage, Mark-of-the-Web (NEW-07), jamais de bit
  exécutable (NEW-16).
- T2.8 Limiteur global (ENG-12) testé en temps simulé.
- T2.9 `tresse-cli get <url> [--connexions 8] [--dossier D] [--json]` pour les essais manuels.
- T2.10 Bancs B-01 à B-05 (section 8), résultats dans `docs/perf.md`.

Avancement (2026-12-01) : T2.0 à T2.8 faits. Faux serveur `tresse-testkit` (hyper 1, sans TLS : le
passage https -> http est vérifié par `same_origin`, fonction pure) ; moteur `tresse-engine` : client
de l'ADR-0004, redirections suivies à la main (10 au plus), sonde `Range: bytes=0-0`, analyseur
`Content-Disposition` dans `tresse-core` (fuzzé), ordonnanceur qui coupe à partir de la position
réellement reçue (`SegmentPlan::split_at`), écrivain sur fil bloquant (`sync_data` avant publication),
espace disque (`fs4`), réservation du nom, Mark-of-the-Web Windows, limiteur global en temps simulé.
Le fichier partiel s'appelle `<nom coupé à 200 octets>.<16 caractères de l'identifiant>.part`.
36 tests (15 unitaires, 21 contre le faux serveur).
T2.9 fait : `tresse-cli get` (progression lisible, ou lignes JSON avec `--json`), base d'état
`<dossier>/.tresse-etat.db` qui rend la commande reprenable même après un arrêt brutal ; codes de sortie
0, 1 (échec), 2 (usage). Test `apps/tresse-cli/tests/kill.rs` : arrêts entre 0,5 et 4 s après le
lancement (avant ou après une synchronisation), et des relances doivent réellement reprendre
(`resumedFrom` > 0) ; 12 arrêts sur 32 Mio en CI. Critère complet passé le 2026-12-01 : 100 arrêts
`SIGKILL` sur 1 Gio, 4 connexions à 2 Mio/s, 91 relances reprises, 311 s, fichier final identique
octet pour octet, aucun `.part` ni doublon restant. Une première version du test (arrêts avant
0,75 s, jamais après une synchronisation) passait sans prouver la reprise : elle a révélé, une fois
durcie, que la base n'enregistrait pas la taille avec la progression (corrigé en phase 3), puis
qu'un arrêt tombé entre le renommage final et l'enregistrement de la fin faisait tout retélécharger
sous "nom (1)" : le moteur reconnaît maintenant ce cas (`finished_before_crash`, heuristique
documentée : fichier final de la taille prévue à côté du fichier partiel disparu), et qu'un arrêt
tombé juste après l'enregistrement de la fin faisait retélécharger le fichier : `tresse-cli get` relancé
sur un téléchargement terminé dont le fichier est là répond maintenant aussitôt.
T2.10 fait (2026-12-01) : bancs B-01, B-02 (processeur, écritures), B-03, B-05 et budgets PERF-01 à
PERF-03 mesurés (`apps/tresse-cli/tests/bench.rs`, résultats et écarts dans `docs/perf.md`) ; B-04 à la
recette Windows, B-06 plus tard. Fuzzing `content_disposition` : 1 h, 6 088 934 exécutions, aucun
plantage, corpus réduit à 1 548 fichiers.
Reste : la recette Windows (flux `Zone.Identifier`, arrêts brutaux, B-04) et la décision du
propriétaire sur les écarts de performance (`docs/perf.md`). L'attribut étendu Linux de NEW-07 est fait
en phase 7 (ADR-0015).

Critères de sortie :
- [ ] ENG-01 à ENG-12, REL-01 à REL-03, BRW-01, BRW-02, NEW-02 à NEW-07, NEW-15, NEW-16, NEW-24 verts sur
  les deux systèmes.
- [x] Test de coupure : 100 arrêts brutaux (processus tué) pendant un téléchargement de 1 Gio, chaque fois
  repris jusqu'au bout, SHA-256 final identique à la source (Linux, 2026-12-01 : 91 relances reprises
  sur 100, comparaison octet par octet ; Windows : à refaire lors de la recette Windows).
- [x] Fuzz `content_disposition` et `file_name` : 1 heure chacun sans plantage.
- [ ] Budgets de la section 8 atteints ou écart documenté et accepté : écarts documentés le 2026-12-01
  (PERF-01 à plusieurs connexions, PERF-02, PERF-03, réutilisation des connexions), à accepter par le
  propriétaire ou à corriger en phase 8.

### Phase 3 : service et file d'attente

Tâches :
- T3.1 Acteur `Queue` : commandes (énumération) avec réponses `oneshot`, limite de simultanéité, ordre
  d'ajout, téléchargements en attente de confirmation hors limite (SVC-01, SVC-02, REL-08).
- T3.2 Reprises planifiées par `sleep_until` (REL-04 à REL-07), aucune boucle d'interrogation.
- T3.3 Confirmation, annulation, changement de dossier et de nom en route, fichier terminé déplacé
  (REL-08 à REL-11).
- T3.4 Événements : `broadcast` pour les changements, instantanés de progression à 10 Hz (`watch`).
- T3.5 Démarrage : reprise de l'état, vérification des `.part`, liste des fichiers partiels orphelins
  (jamais supprimés automatiquement).
- T3.6 Classement des liens (SVC-03) ; liste des sites vidéo dans un seul fichier JSON du dépôt, utilisée
  par le Rust (inclus à la compilation) ET par l'extension (fin de la double liste d'IDM-REA).
- T3.7 Arrêt propre (NEW-23).
- T3.8 Mode simulation pour le frontend : implémentation factice du service qui respecte le contrat
  (scénarios : normal, lent, coupures et reprises, échec définitif, capture du navigateur, 10 000
  entrées) ; chaque événement du contrat rejoué au moins une fois (test).
  État (2026-12-01) : simulation en place (`TRESSE_SIMULATION`, comportements choisis par un mot de
  l'adresse, capture, vidéo, liens, outils) ; le test `every_service_event_of_the_contract_is_replayed`
  rejoue chaque événement produit par le service (`resync` vient de la couche de bureau,
  `activateRequested` de l'instance unique, phase 7).

Avancement (2026-12-01) : T3.1 à T3.8 faits. `tresse_service::queue` : acteur qui possède la liste,
une tâche par transfert (nouvelles par messages, jamais deux transferts du même téléchargement en même
temps), machine à états du domaine pour chaque changement, reprises à leur échéance (`sleep_until`),
progression diffusée 10 fois par seconde pendant un transfert seulement (événement `progress` du
contrat, sur le même `broadcast` que les changements : pas de canal `watch` séparé), captures hors
liste et hors limite (`ServiceHandle::capture`, branchée sur le navigateur en phase 4), destination
changée en route appliquée à la fin par un déplacement (réservation du nom, renommage ou copie entre
disques), arrêt propre en moins de 5 secondes, compte rendu de démarrage (fichiers partiels orphelins
listés, jamais supprimés). Liste des sites vidéo partagée : `crates/tresse-service/data/sites-video.json`.
L'application de bureau démarre sur ce service ; `TRESSE_SIMULATION` la remet sur la simulation.
Correctif trouvé par ces tests : la progression regroupée n'enregistrait pas la taille du plan, si bien
qu'un téléchargement tué avant sa fin repartait du début (la base garde maintenant le plan complet ;
test `progress_alone_is_enough_to_resume_after_a_crash`). Tests : 14 en temps simulé avec un faux
exécuteur qui écrit de vrais fichiers, 1 de bout en bout avec le vrai moteur et le faux serveur.

Critères de sortie :
- [x] SVC-01 à SVC-03, REL-04 à REL-11, NEW-23 verts ; tests en temps simulé.
- [x] Test : 200 ajouts simultanés depuis 4 tâches, aucun blocage, état final cohérent.

### Phase 4 : navigateur (IPC, hôte natif, extension)

Tâches :
- T4.1 `tresse-ipc` : types (serde), trames, bornes (NEW-08), versions de protocole ; tests BRW-03 à BRW-06.
- T4.2 Canal local (ADR-0006) : socket Unix + `peer_cred`, tube nommé `first_pipe_instance`, poignée de
  main HMAC (NEW-10) ; tests d'imposteur.
- T4.3 `tresse-host` : lecture d'un message, relais, réponse ; lancement de l'application si besoin sauf
  `ping` et `prepare` (BRW-09, BRW-10) ; aucune journalisation de contenu.
- T4.4 Enregistrement de l'hôte : clés HKCU (Windows, crate `windows-registry`) et manifestes (Linux), à
  chaque démarrage (l'application a pu être déplacée) ; désinstallation propre.
- T4.5 Extension en TypeScript (ADR-0010) : portage de `rules`, `background`, `content`, `popup`,
  `options` ; vérification de l'expéditeur (NEW-13) ; liens magnet laissés au navigateur (EXT-18, NEW-21) ;
  `.torrent` retiré des types capturés (EXT-19) ; analyse anticipée sans cookies (NEW-09).
- T4.6 Instance unique par le canal local (UI-08).

Avancement (2026-12-01) : T4.1 à T4.6 écrits. `tresse-ipc` (trames bornées, messages validés, secret
local, poignée de main HMAC, client bloquant, sans Tokio), serveur du canal dans
`tresse-service::browser` (uid du pair vérifié sous Linux), hôte natif `tresse-host` (un fil, garde-fou de
60 s, application lancée détachée sauf pour `ping` et `prepare`), déclaration de l'hôte aux navigateurs
à chaque démarrage (`tresse-sys::browsers` : manifestes Linux, clés HKCU Windows), instance unique par le
canal (`activate`), extension en TypeScript (`extension/`, 23 tests Deno), hôte livré dans les paquets
deb et rpm (`/usr/bin/tresse-host`) et l'installateur NSIS (crochet). Cookies du navigateur gardés en
mémoire seulement (NEW-01).
Recette Linux du 2026-12-01 (VM Linux Mint 22.3, Chromium 158, paquet .deb) : hôte déclaré à Chromium
au démarrage, canal en 0600 dans un dossier 0700 ; un fichier de 64 Mio cliqué dans Chromium ouvre la
fenêtre de capture (transfert déjà fini pendant l'attente), le fichier final est identique à la source
et Chromium n'en garde pas de copie ; le bouton "Télécharger cette vidéo" apparaît sur le lecteur,
nomme la vidéo d'après la page (S01E03) et la range dans Vidéos, fichier identique. Deux défauts
trouvés, corrigés et revérifiés dans Chromium : une page de l'extension ouverte dans un onglet était
refusée par la vérification de l'expéditeur ; l'état "Navigateur : relié" et le dernier contact étaient
figés en mode réel. Fenêtre de l'extension (EXT-22) : "Relié à Tresse." Taille d'un téléchargement
terminé sans plan (serveur sans plages) perdue au redémarrage : corrigé. Chromium garde l'ancien
service worker d'une extension chargée en ligne de commande, même après une montée de version :
recharger l'extension dans `chrome://extensions` après chaque mise à jour (docs/installation.md).
Reste : menus contextuels, Alt + clic, page d'options, application fermée (EXT-21, EXT-23 à EXT-25),
menu du bouton vidéo, recette Windows, tests de l'extension dans la CI GitHub.

Critères de sortie :
- [x] BRW-03 à BRW-10, EXT-01 à EXT-19, NEW-08 à NEW-10, NEW-13, NEW-21, NEW-22 verts (Linux).
- [ ] Recette manuelle : Chrome et Edge sous Windows, Chromium et Brave sous Linux (EXT-20 à EXT-25).

### Phase 5 : vidéos (yt-dlp)

Tâches :
- T5.1 `tools.toml` et installation vérifiée (NEW-11, NEW-12) ; `cargo xtask update-tools` avec
  vérification GPG de yt-dlp.
- T5.2 Lanceur de processus : `process-wrap` (objet de tâche Windows, groupe de processus Unix),
  `CREATE_NO_WINDOW` sous Windows, variables `PYTHONIOENCODING=utf-8` et `PYTHONUTF8=1`, dossier de travail
  vide dédié, délai par analyse, lignes bornées.
- T5.3 Constructeur d'arguments (MED-05 à MED-09) : `--ignore-config`, `--`, titre nettoyé et `%`
  échappé, en-têtes limités à Referer et User-Agent, cookies du navigateur seulement sur action explicite.
- T5.4 Lecture de la progression (MED-01 à MED-04) ; fuzz `ytdlp_progress`.
- T5.5 Analyse `-J --flat-playlist` (MED-13 à MED-15), cache borné, 2 analyses d'arrière-plan au plus.
- T5.6 Erreurs traduites (MED-16, MED-17, ERR-05), fichiers restants (MED-20), reprise (MED-21, REL-12).
- T5.7 Faux yt-dlp de test (binaire de `tresse-testkit` qui rejoue des sorties enregistrées) ; un test
  réel facultatif (`#[ignore]`) sur une vidéo du domaine public.

Avancement (2026-12-01) : T5.1 à T5.7 faits dans `tresse-media` (détail dans l'ADR-0007, mise en
oeuvre) : manifeste `tools.toml` écrit par `cargo xtask update-tools` (signature GPG de yt-dlp, empreintes
recoupées avec GitHub), installation vérifiée avant toute extraction, lanceur process-wrap, arguments,
progression (fuzz `ytdlp_progress` : 8 millions d'entrées en 15 min, sans défaut), analyse (fuzz
`ytdlp_info` : 6 millions, sans défaut), erreurs traduites et classées, restes retirés, faux yt-dlp.
Test réel du 2026-12-01 : outils épinglés installés depuis GitHub (23 s), film du domaine public
analysé et téléchargé ; il a révélé un défaut hérité d'IDM-REA (miniature impossible à intégrer dans un
WebM : téléchargement perdu), corrigé (`--remux-video`). Vidéos branchées dans la file du service
(`queue::media`) : ajout, analyse (deux à la fois, cache de 10 min), état et installation des outils
(une seule installation, partagée par tout ce qui l'attend), transfert yt-dlp, nouvelles tentatives
(REL-12), reprise après redémarrage (MED-21), restes retirés (MED-20) ; outils dans le dossier local
de l'application (`%LOCALAPPDATA%` sous Windows), ffmpeg recommandé par les paquets Linux.
Recette Linux du 2026-12-01 (VM Linux Mint 22.3, paquet .deb) : apt installe ffmpeg 6.1.1 avec Tresse
(recommandation du paquet) ; une demande vidéo envoyée par l'hôte natif, comme le ferait l'extension,
ouvre la fenêtre Vidéo ; Tresse installe yt-dlp et Deno (environ 80 Mio, vérifiés), puis analyse un
flux HLS de test (Big Buck Bunny, CC BY 3.0 : 10 min 34 s, de 184p à 1080p, tailles estimées) ; en
360p, renommé "Big Buck Bunny : essai", le fichier final est "Big Buck Bunny _ essai.mp4" (36,7 Mo,
H.264 288p + AAC, durée complète), sans aucun reste de yt-dlp ; suivi avec l'étape en cours, fenêtre
"Terminé". Défaut trouvé et corrigé : la vidéo terminée gardait la taille estimée par yt-dlp (37,6 Mo,
"93 %") au lieu de celle du fichier fini.

Critères de sortie :
- [x] MED-01 à MED-21, ERR-05, REL-12, NEW-11, NEW-12 verts.
- [x] Aucune occurrence de `-U` ni de `--exec` dans les arguments générés (test de régression).

### Phase 6 : interface (responsable : frontend)

Plan proposé au responsable du frontend, qui choisit sa technologie (ADR-0002, ADR-0013). Le backend
fournit le contrat, les types générés et le mode simulation ; s'il choisit Tauri, la couche de
commandes Rust (T6.3) se fait à deux.

Tâches :
- T6.1 Projet Tauri + SvelteKit (adapter-static, `ssr = false`, `fallback: 'index.html'`), TypeScript
  strict, Tailwind 4 avec jetons de `visual-style.md`, polices embarquées.
- T6.2 Sécurité Tauri : une capacité par fenêtre, permissions minimales, aucune URL distante, CSP
  (`default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' asset: http://asset.localhost
  data:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none';
  frame-ancestors 'none'`), `freezePrototype: true`, commandes restreintes par fenêtre.
- T6.3 Commandes Rust minces (appel de `tresse-service`), arguments validés, erreurs converties en
  messages sûrs ; types générés par ts-rs (ADR-0008) ; `ui/src/lib/api/client.ts` seul point d'appel.
- T6.4 Progression par `Channel` (10 Hz au plus) ; liste virtualisée au-delà de 500 lignes.
- T6.5 Fenêtres (UI-01 à UI-14) : principale, Ajouter, Capture, Vidéo, Liens, Suivi, Terminé, Échec,
  Réglages, À propos.
- T6.6 Accessibilité : clavier complet, focus visible, rôles ARIA (grille, barre de progression),
  libellés en français, contrastes de `visual-style.md`, "réduire les animations".
- T6.7 Tests : vitest (formatage, magasins), e2e WebDriver (`tauri-driver`) sous Linux et Windows.

Avancement (2026-11-30, à la demande du propriétaire) : T6.1 à T6.5 faits sur le mode simulation
(`apps/tresse-desktop`, 10 fenêtres) ; T6.6 en partie (clavier, rôles ARIA, `svelte-check` sans
avertissement d'accessibilité ; axe-core à brancher) ; T6.7 : vitest fait (23 tests), e2e à écrire.

Avancement (2026-12-01) : T6.6 et T6.7 faits sous Linux. Tests de bout en bout
`apps/tresse-desktop/e2e/` (Deno ; client WebDriver sans dépendance ; WebKitWebDriver pilote
directement l'application en simulation, avec `TAURI_WEBVIEW_AUTOMATION=true`, sans tauri-driver) :
12 parcours (UI-01 à UI-06, UI-09, UI-10, UI-12 à UI-14), axe-core 4.14.1 sur chaque fenêtre et chaque
onglet des réglages, CSP surveillée dans chaque fenêtre. Lancés dans la VM Linux Mint : tout vert, 0
remarque d'axe-core, 0 violation de la CSP. Défauts trouvés et corrigés : aucune page n'avait de
`<title>` ; la liste et le contenu des fenêtres défilaient sans accès au clavier (la grille défile
désormais elle-même, en-tête collé ; le contenu d'une fenêtre devient focalisable quand il déborde) ;
pas de `<main>` ni de `<h1>` dans la fenêtre principale ; Échap sans effet dans la fenêtre de capture
(il vaut maintenant Plus tard, comme la fermer). Reste : e2e sous Windows (tauri-driver +
msedgedriver), branchement dans la CI GitHub (xvfb + webkit2gtk-driver), UI-07 (phase 7), UI-11
(recette manuelle).

Critères de sortie :
- [ ] UI-01 à UI-14 vérifiés (e2e ou recette signée) : tous sauf UI-07 (phase 7) et UI-11 (recette).
- [x] Aucune violation CSP pendant les e2e ; `svelte-check` et `tsc --noEmit` sans erreur ; `npm audit`
  sans vulnérabilité haute.
- [x] Analyse d'accessibilité automatique (axe-core en développement) sans problème grave.

### Phase 7 : intégration système

Tâches :
- T7.1 Zone de notification (menu : Ouvrir, Tout reprendre, Tout mettre en pause, Quitter) ; sous Linux,
  documenter le besoin d'un hôte StatusNotifier (Waybar, KDE ; extension sous GNOME).
- T7.2 Notifications de fin et d'échec (réglables).
- T7.3 Surveillance du presse-papiers (UI-07), activable, sans jamais journaliser le contenu ; tests sous
  Hyprland, GNOME, KDE, Windows.
- T7.4 Démarrage avec le système (désactivé par défaut).
- T7.5 Ouvrir le fichier / le dossier ; confirmation avant d'ouvrir un exécutable (NEW-16).
- T7.6 ADR "Mark-of-the-Web via IAttachmentExecute" : décider de garder le flux écrit en Rust sûr ou
  d'ajouter du COM (`unsafe`) dans `tresse-sys`.

Avancement (2026-12-01) : T7.1 (menu de la zone de notification) et T7.5 (confirmation avant
d'ouvrir un exécutable, NEW-16) étaient faits. T7.3 fait sous Linux : `tresse_sys::clipboard` lit la
sélection CLIPBOARD de X11 (donc aussi sous Wayland par XWayland) avec x11rb, sur notification XFixes
(aucune lecture périodique, aucune lecture quand le réglage est coupé), texte borné à 64 Kio ; le
service applique les règles d'IDM-REA (adresse http(s) seule, 2 048 caractères au plus, page vidéo
connue ou fichier d'une catégorie connue, pas déjà en cours) et émet `clipboardLink` ; la fenêtre
principale affiche un bandeau, "Télécharger" ouvre Ajouter prérempli. Le texte copié n'est jamais
journalisé ni gardé. Vérifié de bout en bout dans la VM (copie par xclip). Sous Windows, pas encore de
surveillance : arboard, prévue d'abord, tire clipboard-win et error-code (licence BSL-1.0, absente de
`deny.toml`). Décidé le 2026-12-01 (ADR-0016) : `clipboard-win` directement, BSL-1.0 par exceptions
nommées ; numéro de séquence relu toutes les 500 ms sans lire le contenu, texte lu seulement quand il
change et que la surveillance est activée ; clippy vert pour la cible Windows, recette Windows à faire. SvelteKit 3 cherche `/_app/version.json` à chaque retour du focus (requête
bloquée par la CSP) : la réponse est servie localement (`hooks.client.ts`), sans élargir la CSP.
T7.4 fait : réglage `startWithSystem` (non par défaut) ; `tresse_sys::autostart` écrit ou retire
l'entrée de session (Linux : `autostart/tresse.desktop`, échappée selon la spécification Desktop Entry,
avec `TryExec` ; un chemin de programme contenant `%` ou `\` est refusé, faute d'écriture que GLib et
le générateur de systemd relisent tous deux ; Windows : valeur `Run\Tresse` de HKCU, que le
désinstallateur NSIS de Tauri retire déjà) ; l'application la suit en mode réel et, lancée avec
`--demarrage`, garde sa fenêtre cachée (`visible: false` dans la configuration, affichée au lancement
ordinaire). Vérifié de bout en bout (service réel, dossiers temporaires) ; échappement relu par
`gio launch` (GLib 2.80) et par le générateur de systemd 255 sur Linux Mint 22.3. Phase 9 : sous AppImage, le chemin du programme est celui du
point de montage, qui change à chaque lancement ; prendre `$APPIMAGE` pour cette entrée et pour l'hôte
natif.
T7.6 fait (ADR-0015, acceptée) : la marque Web reste écrite en Rust sûr pour la v1 (pas
d'`IAttachmentExecute`, donc pas de COM `unsafe`) ; elle est maintenant posée sur le fichier partiel
(ou de travail de yt-dlp) avant son nom final, et le renommage l'emporte. NEW-07 fini : sous Linux,
réglage `recordOriginUrl` (désactivé par défaut, case montrée sous Linux seulement) qui pose
`user.xdg.origin.url` et `user.xdg.referrer.url` (crate `xattr`, prévue au plan) ; testé dans le
moteur, avec yt-dlp (faux) et dans la file.
T7.2 : les fenêtres "Téléchargement terminé" et "Échec" (UI-02, UI-03, réglables dans Réglages >
Fenêtres) tiennent lieu de notifications de fin et d'échec, comme dans IDM et IDM-REA ; pas de
notification du système en v1 (il faudrait tauri-plugin-notification, dépendance non prévue).

Critères de sortie : recette par environnement (Windows 11, Hyprland, GNOME, KDE) signée.

### Phase 8 : durcissement

Tâches :
- T8.1 Campagnes de fuzzing (cibles de 9.4), 8 heures chacune avant une version candidate ; corpus
  commités.
- T8.2 Tests de mutation (`cargo-mutants`) sur core et engine : chaque mutant survivant est tué par un
  nouveau test ou justifié.
- T8.3 Couverture : core >= 90 %, engine >= 85 %, ensemble >= 80 % (repères, pas objectifs en soi).
- T8.4 Audit avec le skill `security-check` ; relecture du modèle de menaces ; `cargo deny`, `cargo audit`,
  `npm audit` ; revue des capacités Tauri.
- T8.5 Endurance : 24 h, 200 téléchargements avec fautes aléatoires du faux serveur ; mémoire stable.
- T8.6 Chaos : arrêts brutaux répétés (Linux : `kill -9`, Windows : `taskkill /F`), coupure réseau,
  disque plein simulé.

Avancement (2026-12-01) :
- T8.1 : les 9 cibles de 9.4 existent (`native_message_frame`, `ipc_frame`, `ipc_json`,
  `checksums_file`, `settings_import` ajoutées ; l'import d'IDM-REA a une conversion pure,
  `parse_idm_rea`) ; `fuzz/campagne.sh [secondes] [cibles]` lance une campagne parallèle en priorité
  basse puis réduit les corpus. Première campagne sur les 5 nouvelles cibles (2026-12-01, 46 min en
  parallèle, interrompue avant la fin prévue d'une heure) : aucun plantage ; 43 millions
  d'exécutions pour `native_message_frame`, 67 millions pour `ipc_frame`, 30 millions pour
  `ipc_json`, 3,4 millions pour `checksums_file`, 9,2 millions pour `settings_import` ; corpus réduits
  (cmin) et commités. La campagne de 8 h par cible se lance juste avant la version candidate
  (`fuzz/campagne.sh`).
- T8.2 (2026-12-01, cargo-mutants 27.1.0, `--gitignore true`) : `tresse-core` : 383 mutants, 37
  survivants au premier passage (bornes exactes : 8 Kio de `Content-Disposition`, 1 000 caractères
  du détail serveur, 240 octets des noms ; échappements `%xx` en minuscules ; messages par famille
  de statut HTTP ; erreurs de plan plein ; noms d'états) ; 11 tests ajoutés ou complétés, il en
  reste 2, équivalents et justifiés : `high << 4 | low` -> `^` (les bits ne se recouvrent jamais) et
  `name.len() - e.len() - 1` -> `/ 1` dans `truncate_keeping_extension` (la coupe s'arrête toujours
  avant le point, la fin du radical ne change rien). 4 mutants bouclent sans fin : détectés par le
  délai. `tresse-engine` : 212 mutants, 29 survivants au premier passage (chemins de nouvelle
  tentative du segmenté, 429/503 et 5xx, recul exponentiel, `Scheduler`, fichier fini avant un arrêt,
  page HTML sans plages, cadence des progressions, délai réseau, dernier octet d'un segment) ; 17
  tests ajoutés ou renforcés (NEW-03 relancé avec un plan enregistré ; le faux serveur accepte `0`
  dans `fail_first` pour laisser passer la sonde). Restent 6, équivalents et justifiés :
  `Resume.received` jamais lu par le moteur ; exposant du recul `failures / 1` (1,24 s au lieu de
  1,02 s, indistinguable sans test fragile) ; fins de réponse `allowed < len` et `position > end` en
  fin de `stream_range` (une itération de plus, même résultat) ; borne `<` de `ensure_space`
  (espace libre exact impossible à fixer). Les mutants qui bouclent sans fin sont détectés par le
  délai.
- T8.3 : couverture des lignes (cargo-llvm-cov 0.9.2) : core 97,3 %, engine 94,8 %, ensemble 82,0 %
  (store 92,5 %, media 94,9 %, ipc 91,5 %, service 83,6 %) ; l'application de bureau est couverte par
  les parcours de bout en bout (WebKitWebDriver), que llvm-cov ne compte pas.
- T8.4 (en cours) : journaux de 6.8 en place (NEW-14 : `tracing`, `RedactedUrl` du domaine, fichiers
  quotidiens `journaux/tresse.<date>.log` gardés 7 jours, Tresse au niveau `info` et ses dépendances
  aux avertissements, `RUST_LOG` pour le développement ; test qui capte tout pendant une capture avec
  cookies, identifiants et paramètres, et qui échoue si l'adresse complète fuit) ; NEW-19 : aucun port
  réseau entrant (test sur `/proc`, avec témoin). Outils : `cargo deny`, `cargo audit`, `npm audit`
  (interface, extension) sans remarque, crates toutes publiées depuis plus de 72 h, gitleaks : une
  alerte, faux positif (clé publique `key` du manifeste de l'extension, qui fixe son identifiant).
  Relecture du modèle de menaces : deux parades manquaient, ajoutées le 2026-12-01 (T17 : connexion
  non chiffrée signalée ; T31 : adresse du réseau local signalée, y compris après une redirection ;
  champs `unencrypted` et `localNetwork` de l'instantané). Rapport : `docs/audit-2026-12-01.md`
  (aucune faille restante, actions du propriétaire listées).
- T8.5 : banc d'endurance `crates/tresse-service/tests/endurance.rs` (ignoré en CI) : la file réelle
  télécharge par tours de 200 fichiers servis avec des fautes tirées au hasard (coupures, silence,
  `503`, débit lent, serveur sans plages, taille inconnue, sans `ETag`), 10 à la fois et 4 connexions
  chacun ; chaque tour vérifie que tout se termine, que chaque fichier est identique à sa source et
  que rien ne reste sur le disque après retrait ; sur la durée, la mémoire résidente reste stable.
  Essai de 3 min : 9 tours (1 800 fichiers), 151 à 204 Mio résidents (service, moteur et faux serveur
  dans le même processus). Campagne d'une heure (2026-12-01, graine 1796154210) : 182 tours, 36 400
  fichiers tous identiques à leur source, rien laissé sur le disque, mémoire résidente entre 135 et
  222 Mio sans dérive (155 Mio au premier tour, 202 Mio au dernier). Les 24 h se lancent avant la
  version candidate
  (`TRESSE_ENDURANCE_MINUTES=1440`, `TRESSE_ENDURANCE_SEED` rejoue un tirage).
- T8.6 : `apps/tresse-cli/tests/chaos.rs` : la file réelle (`tresse-cli lot`) est tuée brutalement
  (SIGKILL ; `TerminateProcess`, comme `taskkill /F`, sous Windows) pendant 4 téléchargements, puis
  relancée : fichiers identiques à leurs sources, ni partiel, ni doublon, ni base mise de côté, et au
  moins une reprise en milieu de fichier par arrêt (NEW-17 fait ; essai : 4 arrêts, 16 reprises,
  35 s ; campagne : `TRESSE_CHAOS_KILLS=100`). `lot` relancé sur le même dossier reprend ses
  téléchargements (`.tresse-lot.json`) au lieu de les ajouter une seconde fois. Disque plein
  (`--ignored`, tmpfs de 64 Mio dans un espace de noms utilisateur, sans droits root) : fichier trop
  gros refusé avant d'écrire ; disque rempli en route par un autre programme : échec propre, avec un
  message qui parle du disque (la base d'état, sur le même disque, répondait "erreur SQLite" :
  `StoreError::DiskFull` le nomme) ; place libérée : reprise jusqu'au bout, fichier identique. La
  coupure réseau est jouée par le faux serveur (connexion coupée, silence) dans les tests du moteur et
  le banc d'endurance.

Critères de sortie : tous les contrôles verts, rapport d'audit avec actions restantes.

### Phase 9 : empaquetage, signature, publication

Tâches :
- T9.1 Paquets (ADR-0012) : NSIS par utilisateur + archive portable (Windows) ; AppImage, `.deb`, `.rpm`,
  PKGBUILD AUR (Linux).
- T9.2 Icônes générées depuis `tresse-icone-app.svg` (ICO 16 à 256 px, PNG 16 à 512 px).
- T9.3 Signature Windows, `SHA256SUMS` signé (minisign), clé du module de mise à jour en secret protégé.
- T9.4 SBOM CycloneDX, `cargo auditable`, attestation de provenance.
- T9.5 Guide de migration depuis IDM-REA (import, nouvelle extension, retrait de l'ancien hôte natif
  avec l'accord de l'utilisateur).
- T9.6 Liste de publication (13.3) déroulée sur des machines vierges.

Avancement (2026-11-30, à la demande du propriétaire : "que l'installation soit le plus facile
possible") : T9.1 en partie (installateur NSIS par utilisateur, `.deb` et `.rpm` construits par
`release.yml` sur tag, avec `SHA256SUMS` ; scripts `scripts/installer.sh` et `scripts/installer.ps1`
depuis les sources ; AppImage, archive portable et PKGBUILD restent à faire) ; `.deb` installé et
recetté sur Linux Mint 22.3 en machine virtuelle. T9.2 à T9.6 à faire. Détails : `docs/installation.md`.
- T9.1 (2026-12-01, suite) : archive portable Windows (`release.yml` : `tresse-desktop.exe`,
  `tresse-host.exe` et le repère `tresse-portable.txt` ; `tresse_ipc::explicit_data_dir` range alors
  base, secret, outils et journaux dans `donnees\` à côté du programme, pour l'application comme pour
  l'hôte natif) ; `packaging/arch/PKGBUILD` (construit depuis l'étiquette, ou la copie locale par
  `TRESSE_SOURCE`, réseau seulement dans `prepare()` ; construit le 2026-12-01 sur Omarchy depuis la copie
  locale : paquet de 8 Mio, binaires, raccourci, 7 tailles d'icônes, aucune bibliothèque manquante). AUR : après la décision de licence
  (ADR-0011). AppImage reste à faire (outils à épingler par empreinte).
- T9.2 (2026-12-01) : fait. `scripts/icones.sh` rend `tresse-icone-app.svg` (rsvg-convert, magick) en
  PNG de 16, 32, 48, 64, 128, 256 et 512 px et en ICO de 16 à 256 px ; les icônes déjà commitées
  sont identiques au pixel près au rendu du script ; 16, 48 et 64 px ajoutées aux paquets et à
  `scripts/installer.sh`.
- T9.5 (2026-12-01) : reprise branchée au premier démarrage (`Config::idm_rea`, base neuve
  seulement, jamais après une base abîmée mise de côté ; téléchargements et réglages enregistrés au
  premier tour de l'acteur ; récapitulatif `getInfo.import` affiché dans la fenêtre principale ;
  2 tests d'intégration) ; guide `docs/migration-idm-rea.md` (nouvelle extension, retrait facultatif
  de l'hôte `local.idm_rea.download_manager` par l'utilisateur). Reste la recette sur Windows avec de
  vraies données d'IDM-REA.

Critères de sortie : version signée construite par la CI à partir d'un tag, installée, mise à jour et
désinstallée proprement sur Windows 11, Arch et Ubuntu LTS.

---

## 6. Règles de code du projet

En plus des skills `rust-stack` et `code-craft` (qui priment en cas de doute).

### 6.1 Lints
- Modèle de workspace de `rust-stack` (pedantic, `unwrap_used`, `panic`, `indexing_slicing`,
  `await_holding_lock`, `allow_attributes_without_reason`...).
- En plus, dans `tresse-core` et `tresse-engine` : `#![warn(clippy::arithmetic_side_effects)]` (calcul
  des positions d'octets : `checked_*` ou `saturating_*` explicites).
- `missing_docs` en `warn` sur les crates de bibliothèque.

### 6.2 Erreurs
- Une énumération `thiserror` par crate, avec la cause attachée (`#[source]`).
- La conversion en message utilisateur (français) se fait en un seul endroit (`tresse-core::messages`) ;
  l'interface ne reçoit jamais `to_string()` d'une erreur interne.
- `anyhow` seulement dans les binaires et `xtask`.

Exemple de forme attendue :

```rust
/// Erreur du moteur de téléchargement.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("le serveur a répondu {status}")]
    Http { status: u16, kind: ErrorKind },
    #[error("plage d'octets inattendue (attendu {expected}, reçu {received:?})")]
    UnexpectedRange { expected: u64, received: Option<u64> },
    #[error("écriture disque impossible")]
    Disk(#[source] std::io::Error),
    #[error("aucune donnée reçue depuis {0:?}")]
    Stalled(std::time::Duration),
}
```

### 6.3 Types
- Analyser à la frontière, ne plus revérifier ensuite ("parse, don't validate") : l'IPC produit des
  `HttpUrl`, `FileName`, etc. ; le reste du code ne voit jamais de `String` brute venue de l'extérieur.
- Pas de booléens qui changent le comportement : deux fonctions ou une énumération.
- Pas plus de trois paramètres positionnels : au-delà, une structure nommée.
- Conversions numériques par `TryFrom`, jamais `as` sur une valeur externe.

### 6.4 Asynchrone
- Aucun appel bloquant dans une tâche async (fichiers, SQLite, hachage d'un gros fichier) :
  `spawn_blocking` ou fil dédié.
- Aucun verrou standard tenu au-delà d'un `.await`.
- Canaux toujours bornés.
- Chaque attente réseau ou processus a un délai (`tokio::time::timeout`).
- Dans un `select!`, chaque branche doit être sûre à l'annulation (pas d'état à moitié écrit).
- Aucune tâche créée hors du `TaskTracker`.

Forme attendue d'une connexion qui lit avec délai et annulation :

```rust
loop {
    let chunk = tokio::select! {
        () = cancel.cancelled() => return Err(EngineError::Cancelled),
        lu = tokio::time::timeout(STALL, response.chunk()) => match lu {
            Err(_) => return Err(EngineError::Stalled(STALL)),
            Ok(resultat) => resultat.map_err(EngineError::from)?,
        },
    };
    let Some(octets) = chunk else { break };
    limiter.acquire(octets.len()).await;
    // Canal borné : si l'écrivain est en retard, la connexion attend (contre-pression).
    writer.send(Block { offset: position, data: octets }).await.map_err(|_| EngineError::WriterGone)?;
    position = position.checked_add(len_u64).ok_or(EngineError::Overflow)?;
}
```

(Schéma : les noms `Block`, `limiter`, `len_u64` sont à définir ; vérifier l'API exacte de reqwest
`Response::chunk` sur docs.rs pour la version du `Cargo.lock`.)

### 6.5 Fichiers
- Écriture positionnelle complète, identique sur les deux systèmes (code Rust standard sûr) :

```rust
use std::fs::File;
use std::io;

/// Écrit tout `data` à la position `offset`, sans déplacer de curseur partagé (Unix)
/// ni dépendre de lui (Windows).
pub fn write_all_at(file: &File, mut data: &[u8], mut offset: u64) -> io::Result<()> {
    while !data.is_empty() {
        #[cfg(unix)]
        let written = std::os::unix::fs::FileExt::write_at(file, data, offset)?;
        #[cfg(windows)]
        let written = std::os::windows::fs::FileExt::seek_write(file, data, offset)?;
        if written == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "écriture nulle"));
        }
        data = data.get(written..).unwrap_or_default();
        offset = offset
            .checked_add(u64::try_from(written).map_err(|_| io::Error::other("taille"))?)
            .ok_or_else(|| io::Error::other("position hors limites"))?;
    }
    Ok(())
}
```

- Petits fichiers (secret, export) : fichier temporaire dans le MÊME dossier, `sync_all`, renommage,
  puis (Linux) `sync_all` du dossier.
- Nom final : réservation par `OpenOptions::new().write(true).create_new(true)`, puis renommage du
  `.part` par-dessus la réservation ; en cas d'échec de réservation : `nom (1).ext`, `nom (2).ext`...
- Jamais de suppression automatique d'un fichier qui n'a pas été créé par Tresse.
- Jamais de permission d'exécution posée sur un fichier téléchargé.

### 6.6 Noms de fichiers (`FileName`)
Dans l'ordre :
1. Garder le dernier composant (séparateurs `/` et `\`).
2. Normaliser en NFC.
3. Retirer les caractères de contrôle (U+0000 à U+001F, U+007F à U+009F) et de direction (U+200E, U+200F,
   U+202A à U+202E, U+2066 à U+2069).
4. Remplacer les caractères interdits sous Windows (`< > : " / \ | ? *`) par `_`.
5. Retirer espaces et points finaux ; un nom vide devient `telechargement`.
6. Préfixer `_` les noms réservés Windows (CON, PRN, AUX, NUL, COM0 à COM9, LPT0 à LPT9, et COM ou LPT
   suivis de U+00B9, U+00B2 ou U+00B3, que Windows compte comme des chiffres), avec ou sans extension ;
   la comparaison porte sur la partie qui précède le premier point (`NUL.tar.gz` est réservé).
7. Tronquer à 200 caractères et 240 octets UTF-8 en gardant l'extension (si elle fait 20 caractères au
   plus). La limite de 20 caractères ne sert qu'à la troncature : `FileName::new` accepte une extension
   plus longue.

Tests : un tableau de cas (dont des noms en arabe, en chinois et des emojis écrits en échappements
`"\u{...}"` pour respecter la règle ASCII des sources) + propriétés + fuzzing.

### 6.7 Processus externes
- `std::process::Command` (ou `tokio::process`) avec chemin absolu et tableau d'arguments ; jamais de
  shell, jamais de `.bat` / `.cmd`.
- `--` avant toute adresse ou valeur venue de l'extérieur.
- Délai, annulation qui tue tout l'arbre de processus, sorties lues ligne par ligne avec une longueur
  maximale.

### 6.8 Journaux
- `tracing` avec champs nommés ; fichiers tournants quotidiens (`tracing-appender`), 7 jours gardés.
- Type `RedactedUrl` : affiche `schéma://hôte/chemin` sans identifiants ni paramètres.
- Jamais : cookies, en-têtes Authorization, contenu du presse-papiers, corps de réponse.
- Niveau `info` par défaut ; `RUST_LOG` pour le développement.
- Les données externes sont des champs (jamais concaténées dans le message), retours à la ligne
  neutralisés.

### 6.9 Tests (règles d'écriture)
- Nommer par le comportement : `rel_07_pausing_cancels_the_planned_retry`.
- Aucun accès réseau externe dans les tests (sauf `#[ignore]` explicites) ; faux serveur local.
- Temps simulé (`tokio::time::pause`) pour les délais et reprises ; aucun `sleep` réel de plus de 100 ms.
- Un bug corrigé = un test qui le reproduit d'abord.
- Jamais de test supprimé, affaibli ou ignoré pour faire passer la CI.

### 6.10 TypeScript (interface et extension)
- `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes` ; aucun `any` (lint).
- Aucun `{@html}`, `innerHTML`, `outerHTML`, `insertAdjacentHTML` avec une donnée externe ; préférer les API
  DOM (`textContent`).
- Types échangés générés (ts-rs), jamais réécrits à la main.
- Dépendances npm minimales, `package-lock.json` commité, `npm ci` en CI, aucun script `postinstall`
  non lu.

---

## 7. Sécurité : exigences

Le détail des menaces et des parades est dans `05-modele-de-menaces.md`. Exigences numérotées, chacune
vérifiée par un test, un contrôle ou une revue :

| ID | Exigence | Vérification |
|---|---|---|
| SEC-01 | TLS toujours vérifié ; aucune option pour le désactiver | Test + recherche de `danger_accept_invalid` dans le code (CI) |
| SEC-02 | Cookie et Authorization ne quittent jamais l'origine exacte (schéma, hôte, port) | BRW-01, NEW-02 |
| SEC-03 | Cookies jamais écrits en clair (base, journaux, exports) | NEW-01, NEW-14 |
| SEC-04 | Noms de fichiers nettoyés (6.6), aucun écrasement | ENG-07, NEW-05, NEW-06 |
| SEC-05 | Entrées bornées partout (NEW-08) | Tests de dépassement |
| SEC-06 | Canal local réservé à l'utilisateur et authentifié | NEW-10 |
| SEC-07 | Messages de l'extension vérifiés (expéditeur, schéma, bornes) | NEW-13, BRW-06 |
| SEC-08 | Analyse anticipée sans cookies | NEW-09 |
| SEC-09 | Outils épinglés et vérifiés, extraction sûre | NEW-11, NEW-12 |
| SEC-10 | Aucun shell, `--` avant les adresses, jamais `--exec` | Test de régression des arguments |
| SEC-11 | Mark-of-the-Web, aucun bit exécutable, confirmation avant d'ouvrir un exécutable | NEW-07, NEW-16 |
| SEC-12 | Interface : CSP stricte, capacités minimales, aucun contenu distant, aucun HTML injecté | Revue + e2e |
| SEC-13 | Mises à jour signées | NEW-20 |
| SEC-14 | Aucun port entrant | NEW-19 (test : liste des sockets à l'écoute pendant les e2e) |
| SEC-15 | Dépendances vérifiées (nom, âge > 72 h, licence), `cargo deny`, `cargo audit`, `npm audit` | CI |
| SEC-16 | Actions GitHub officielles, épinglées par SHA, permissions minimales, secrets en environnement protégé | Revue des workflows |
| SEC-17 | Journaux sans secret | NEW-14 (test qui cherche des cookies factices dans les journaux) |
| SEC-18 | Aucun panic sur donnée externe | Lints + fuzzing |

Contrôles de sécurité (skill `security-check`) : à la fin des phases 2, 4, 5, 6, 9, et avant chaque
version publique. Toujours finir par le rapport (fait / à faire / actions du propriétaire).

---

## 8. Performance : budgets et mesures

### 8.1 Budgets v1 (à confirmer par la première mesure, puis tenus)

| ID | Mesure | Budget |
|---|---|---|
| PERF-01 | Débit sur boucle locale, 1 Gio, 8 connexions | Limité par le disque, pas par Tresse : >= 90 % du débit d'écriture séquentielle mesuré par `dd` / `diskspd` sur la même machine |
| PERF-02 | Processeur à 100 Mo/s | <= 10 % d'un coeur pour le service |
| PERF-03 | Mémoire du service, 3 téléchargements x 8 connexions | <= 60 Mo (hors WebView) ; mémoire en attente bornée par construction |
| PERF-04 | Mémoire totale au repos (avec WebView) | Mesurée et suivie ; alerte si +20 % d'une version à l'autre |
| PERF-05 | Démarrage jusqu'à la fenêtre utilisable | <= 1,5 s (SSD) |
| PERF-06 | Réponse de l'hôte natif à `ping`, application lancée | <= 50 ms |
| PERF-07 | Liste de 10 000 entrées : défilement | Fluide (pas d'image perdue visible) grâce à la virtualisation |
| PERF-08 | Démarrage avec 10 000 entrées d'historique | <= 200 ms de lecture de base |
| PERF-09 | Arrêt avec 3 téléchargements actifs | <= 5 s, progression cohérente |

### 8.2 Bancs
| Banc | Ce qu'il mesure | Outil |
|---|---|---|
| B-01 | Débit 100 Mio / 1 Gio / 10 Gio, 1, 4, 8, 16 connexions | faux serveur local + `tresse-cli --json` |
| B-02 | Processeur et appels système par Go | `perf stat` (Linux), Gestionnaire des tâches / WPR (Windows) |
| B-03 | Mémoire (RSS) au cours du temps | `/proc/<pid>/status`, `heaptrack` (Linux) |
| B-04 | NTFS : coût de la première écriture lointaine (remplissage de zéros) | faux serveur qui sert le dernier segment en premier |
| B-05 | 1 000 petits fichiers de 100 Kio | durée totale, connexions ouvertes |
| B-06 | Latence simulée (50 et 200 ms) et pertes | serveur de test avec délai programmable ; `tc netem` sous Linux seulement avec l'accord du propriétaire (droits root) |

Méthode : mode release, machine au repos, 5 exécutions, médiane et dispersion notées dans `docs/perf.md`
(date, machine, version, commande). Comparaison avec IDM-REA sur la même machine Windows pour B-01 et B-03.
Une optimisation qui complique le code arrive avec sa mesure avant/après dans la PR.

### 8.3 Leviers connus (à appliquer seulement mesure à l'appui)
- Taille des blocs de lecture (64 Kio par défaut) et regroupement des écritures (>= 1 Mio contigu).
- Capacité du canal connexion -> écrivain (8 blocs par connexion).
- Fréquence de `sync_data` (2 s ou 256 Mio depuis le 2026-12-15 ; 64 Mio avant).
- Réservation des blocs sous Linux (`fs4`).
- Allocateur `mimalloc` : seulement si le profil montre que l'allocation domine.

---

## 9. Stratégie de test

### 9.1 Pyramide
| Niveau | Quoi | Où | Temps visé |
|---|---|---|---|
| Unitaires et propriétés | Logique pure de core (états, segments, noms, politiques) | `crates/*/src` | < 5 s |
| Intégration | Moteur contre le faux serveur, store sur base temporaire, IPC entre deux tâches, hôte natif réel | `crates/*/tests` | < 2 min |
| Extension | Règles en TypeScript | `extension/tests` (Deno) | < 5 s |
| Interface | Formatage, magasins (vitest) ; parcours e2e (WebDriver) | `apps/tresse-desktop` | < 10 min |
| Fuzzing | Analyseurs | `fuzz/` (nightly, hors CI normale) | campagnes |
| Mutation | Qualité des tests | `cargo mutants` (avant version) | campagnes |
| Endurance et chaos | Robustesse | scripts `xtask` | 24 h avant version |

### 9.2 Parité
Le catalogue est le juge : `cargo xtask behaviors` échoue si un comportement marqué FAIT n'a pas de test,
ou si un test cite un identifiant inconnu.

### 9.3 Faux serveur et faux outils
- Faux serveur HTTP (T2.0) : chaque faute est un paramètre ; chaque test décrit son scénario en une
  structure lisible.
- Faux yt-dlp : rejoue des sorties réelles enregistrées (fixtures), y compris des lignes malformées.
- Certificat de test généré à la volée pour les scénarios HTTPS.

### 9.4 Cibles de fuzzing
`content_disposition`, `file_name`, `native_message_frame`, `ipc_frame`, `ipc_json`, `ytdlp_progress`,
`ytdlp_info_json`, `checksums_file`, `settings_import`.

### 9.5 Tests de coupure (P7, P8)
- Stockage de test qui "oublie" les écritures non synchronisées : après simulation de coupure, la
  progression relue ne doit jamais dépasser les données présentes.
- Processus réel tué pendant le téléchargement (Linux et Windows), 100 fois, SHA-256 final vérifié.

---

## 10. Intégration et livraison continues

### 10.1 `ci.yml` (chaque PR et chaque poussée sur `main`)
| Job | Systèmes | Étapes |
|---|---|---|
| rust | ubuntu-24.04, windows-2025 | `cargo fmt --check` ; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` ; `cargo nextest run --workspace --locked` ; tests de documentation |
| contrôles | ubuntu-24.04 | `cargo deny check` ; `cargo audit` ; `cargo xtask check-layers` ; `cargo xtask behaviors` ; types ts-rs à jour |
| interface (ajouté par le frontend) | ubuntu-24.04, windows-2025 | `npm ci` ; `svelte-check` ; `tsc --noEmit` ; vitest ; `npm audit --audit-level=high` |
| extension | ubuntu-24.04 | `tsc --noEmit` ; `deno test` |
| e2e | ubuntu-24.04 (xvfb), windows-2025 | construction de l'application, tauri-driver, parcours principaux |

Règles : actions officielles seulement (`actions/checkout`, `actions/setup-node`...), épinglées par SHA ;
`permissions: contents: read` ; outils (`cargo-deny`, `cargo-audit`, `cargo-nextest`) installés en version
épinglée avec `--locked` ; artefacts seulement en cas d'échec, 7 jours de rétention ; aucune action
tierce de cache sans accord du propriétaire.

### 10.2 `release.yml` (sur tag `vX.Y.Z`, environnement protégé avec approbation)
Construction Windows et Linux -> `cargo auditable` -> paquets Tauri -> signatures (Windows, minisign,
module de mise à jour) -> `SHA256SUMS` signé -> SBOM -> attestation de provenance -> brouillon de version
GitHub. Publication manuelle après vérification.

### 10.3 `tools-update.yml` (hebdomadaire)
`cargo xtask update-tools` : nouvelles versions de yt-dlp / Deno / ffmpeg, vérification des signatures et
empreintes, PR automatique. Fusion humaine seulement.

---

## 11. Exploitation et support

- Journaux : emplacement en 3.8, rotation quotidienne, 7 jours.
- "Exporter un diagnostic" (Réglages > Avancé) : versions, système, réglages (sans cookies), 500
  dernières lignes de journal déjà caviardées, état des outils ; l'utilisateur relit avant d'envoyer.
- Sauvegarde : "Exporter la liste" (JSON sans cookies) et "Importer".
- Désinstallation : retirer les clés HKCU et manifestes d'hôte natif ; proposer (sans l'imposer) de
  supprimer la base, les outils et les journaux ; ne jamais toucher aux fichiers téléchargés.
- Migration depuis IDM-REA : import au premier démarrage si `%LOCALAPPDATA%\DownloadManager` existe,
  avec un écran récapitulatif (ce qui est importé, ce qui ne l'est pas : cookies, torrents).

---

## 12. Registre des risques

| ID | Risque | Proba. | Impact | Parade | Signal d'alerte |
|---|---|---|---|---|---|
| R01 | Droits sur le code d'origine non clarifiés | Moyenne | Fort | Prérequis bloquant (ADR-0011) | Pas de LICENSE au démarrage |
| R02 | Écarts entre WebView2 et WebKitGTK | Forte | Moyen | e2e sur les deux, CSS simple, pas d'API récente sans test de présence | Bogue d'affichage propre à un système |
| R03 | Presse-papiers et zone de notification sous Wayland | Forte | Faible | Fonctions dégradées documentées, recette par environnement | Signalements Hyprland / GNOME |
| R04 | Remplissage de zéros NTFS qui ralentit le début | Moyenne | Moyen | Banc B-04 avant optimisation | Débit faible les premières secondes |
| R05 | Changements de yt-dlp et des sites (YouTube) | Forte | Moyen | Mise à jour hebdomadaire vérifiée, bouton de mise à jour vérifiée | Hausse des échecs d'analyse |
| R06 | Faux positifs antivirus (yt-dlp, binaires non signés) | Moyenne | Moyen | Signature, réputation, binaires officiels | Signalements Windows Defender |
| R07 | SmartScreen malgré la signature | Moyenne | Moyen | Signature dès la bêta pour construire la réputation | Alertes à l'installation |
| R08 | Navigateurs Linux en Flatpak / Snap sans messagerie native | Forte | Moyen | Documenter, proposer les paquets non isolés | "Extension non reliée" |
| R09 | Dépendance compromise (crates, npm, actions) | Faible | Fort | SEC-15, SEC-16, hooks, verrous | Avis RustSec, `npm audit` |
| R10 | Débordement de périmètre (torrents, planificateur...) | Moyenne | Moyen | ADR-0009, périmètre 1.2 | PR hors plan |
| R11 | Personne unique (facteur bus) | Forte | Moyen | Documentation vivante, ADR, tests comme spécification | Connaissance hors dépôt |
| R12 | Concurrents Rust/Tauri déjà présents (ODM, DLMan) | Forte | Faible | Se distinguer : fiabilité prouvée, sécurité, vidéo, français soigné | - |
| R13 | `librqbit` ou autre moteur torrent inadapté plus tard | Moyenne | Faible (v1) | ADR à la reprise du sujet | - |

---

## 13. Annexes

### 13.1 Liste de contrôle d'une PR
Voir 4.4 (à copier dans `.github/pull_request_template.md`).

### 13.2 Liste de fin de phase
- [ ] Critères de sortie de la phase cochés, preuves (sorties de commandes) jointes.
- [ ] Catalogue à jour ; `cargo xtask behaviors` vert.
- [ ] Skill `security-check` passé si la phase touche une frontière ; rapport archivé dans `docs/audits/`.
- [ ] `docs/perf.md` à jour si la phase touche le moteur ou l'interface.
- [ ] Démonstration (captures ou vidéo courte).
- [ ] Question "qu'aurais-je voulu savoir au début ?" : réponse notée (CLAUDE.md du projet ou skill).

### 13.3 Liste de publication
- [ ] CHANGELOG à jour, numéro de version partout (`Cargo.toml`, `tauri.conf.json`, manifeste de
  l'extension) via `cargo xtask version X.Y.Z`.
- [ ] CI verte sur le commit de la version ; fuzzing 8 h sans plantage ; endurance 24 h.
- [ ] Audit de sécurité fait, rien de critique ouvert.
- [ ] Paquets installés, mis à jour (depuis la version précédente) et désinstallés sur machines vierges :
  Windows 11, Arch, Ubuntu LTS.
- [ ] Signatures vérifiées (Windows, minisign, mise à jour), SBOM et attestation publiés.
- [ ] Notes de version relues (français).

### 13.4 Modèles
- ADR : `adr/0000-modele.md`.
- Entrée du catalogue : `| ID | Comportement observable | Source | Statut |`.

### 13.5 Consigne type pour une session Claude Code

```
Tâche : T2.4 (méthodologie), comportements ENG-04, REL-01, NEW-03.
Contexte : lire docs/03-methodologie.md sections 3.7, 6.4, 6.5 ; ADR-0004 et ADR-0005 ; code de
crates/tresse-engine.
Attendu : tests d'abord (noms eng_04_..., rel_01_..., new_03_...), puis code ; skills rust-stack et
code-craft ; aucune nouvelle dépendance sans me le demander.
Preuve : sorties de cargo clippy et cargo test ; statuts mis à jour dans docs/04-comportements.md.
```
