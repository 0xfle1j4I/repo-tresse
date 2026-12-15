# Contrat backend / frontend (version 0, brouillon)

À l'attention du responsable du frontend. Ce document dit ce que le backend Rust fournit à l'interface,
sous quelle forme, et ce que l'interface ne doit jamais faire elle-même. Décision : ADR-0013.

Statut : v0 (brouillon), à relire ensemble. Les types sont dans la crate `tresse-api` (T1.8) ;
`cargo xtask types` les exporte en TypeScript dans `apps/tresse-desktop/ui/src/lib/types/generated/`
(avec la constante `API_VERSION`) et la CI vérifie qu'ils sont à jour. Les tests
`crates/tresse-api/tests/contrat.rs` rejouent les exemples de la section 7.

## 1. Principes

1. Le backend est la seule source de vérité : liste, états, progression, réglages.
2. L'interface ne fait aucune entrée-sortie : pas d'accès disque, pas de requête réseau, pas de
   lancement de programme, pas d'ouverture d'URL. Elle demande au backend (`openFile`, `openFolder`...).
3. L'interface ne fait pas d'interrogation périodique ("polling") : elle s'abonne aux événements.
4. Toute chaîne venue du backend peut venir d'Internet (nom de fichier, titre de page, message d'un
   serveur) : affichage en texte seulement, jamais interprétée comme du HTML.
5. Les messages destinés à l'utilisateur sont fournis en français par le backend (`message`) ;
   l'interface peut les afficher tels quels.

## 2. Transport

- Recommandé : Tauri 2 dans le même processus. Une commande Tauri par opération (nom identique à la
  section 4), un `Channel` pour les événements (section 5).
- Autre technologie ou autre processus : le même JSON, une requête et une réponse par message, sur le
  canal local authentifié du backend (ADR-0006).
- Version : `getInfo` renvoie `apiVersion`. L'interface refuse de démarrer avec une version qu'elle ne
  connaît pas et affiche un message clair.

## 3. Conventions JSON

| Sujet | Règle |
|---|---|
| Noms des champs | camelCase |
| Identifiants | UUID en chaîne (`"7f3c0d2e-..."`) |
| Tailles | entiers en octets (toujours < 2^53, donc sûrs en JavaScript) ; côté TypeScript : `number` |
| Vitesses | octets par seconde, entier |
| Durées | secondes, entier (`etaSeconds`) |
| Dates | chaînes RFC 3339 en UTC (`"2026-11-30T14:05:00Z"`) |
| Énumérations | chaînes camelCase (`"downloading"`, `"retrying"`) |
| Champs absents | omis (pas de `null`) quand la valeur n'existe pas |
| Choix | jamais de booléen qui change le comportement : une énumération (`"startMode": "now"`) |

## 4. Opérations (requête -> réponse)

| Opération | Paramètres | Réponse | Phase backend |
|---|---|---|---|
| `getInfo` | - | `{ apiVersion, appVersion, platform, mode: "simulation" \| "real", import? }` ; `import` : données d'IDM-REA reprises à ce démarrage (le premier), `{ downloads, settings, renamed, restarted, cookiesDropped, torrentsIgnored, skipped }` | 1 |
| `listDownloads` | `{ filter?: { status?, category?, search? }, offset?, limit? (<= 500) }` | `{ items: DownloadSnapshot[], total }` | 3 |
| `getDownload` | `{ id }` | `DownloadSnapshot` (capture en attente comprise) | 3 |
| `addDownload` | `{ url, saveDir?, fileName?, startMode: "now" \| "paused" }` | `DownloadSnapshot` | 3 |
| `addMediaDownload` | `{ url, saveDir?, options: MediaOptions, startMode }` | `DownloadSnapshot` | 5 |
| `classifyLink` | `{ url }` | `{ kind: "file" \| "media", category, fileName? }` (nom nettoyé par le backend) | 3 |
| `analyzeMedia` | `{ url, scope: "single" \| "playlist" }` | `MediaInfo` | 5 |
| `startDownload` / `pauseDownload` | `{ id }` | `DownloadSnapshot` | 3 |
| `startAll` / `pauseAll` | - | `{ affected }` | 3 |
| `removeDownload` | `{ id, files: "keep" \| "deleteCompleted" }` | `{}` | 3 |
| `listMissingFiles` | - | `{ ids }` : terminés dont le fichier n'est plus sur le disque (supprimé ou déplacé hors de Tresse) ; un fichier invérifiable (droits) compte comme présent (NEW-25, ajouté le 2026-12-02, compatible) | 9 |
| `findByAddress` | `{ urls }` (200 au plus ; une adresse invalide est ignorée) | `{ found: [{ url, download }] }` : pour chaque adresse déjà dans la liste, le téléchargement le plus récent, captures en attente exclues ; `url` telle que demandée (NEW-27, ajouté le 2026-12-14, compatible) | 9 |
| `getSchedule` | - | `{ at? }` : départ programmé de la file (RFC 3339, UTC), absent = aucun (NEW-28, ajouté le 2026-12-14, compatible) | 9 |
| `setSchedule` | `{ at? }` (RFC 3339, à venir, une semaine au plus ; absent = annuler) | `{ at? }` ; à l'heure dite, tout repart comme `startAll` et la programmation s'efface ; gardée au redémarrage, oubliée si elle est passée pendant que Tresse était fermé (NEW-28, compatible) | 9 |
| `checkUpdate` | `{ now? }` (`false` si absent) | `{ current, checkedAt?, available? }` ; `available = { version, test }` : version publiée plus récente que `current`, selon `testVersions` ; `now` interroge la liste des versions (erreur `unavailable` si elle est injoignable ou illisible), sinon le dernier résultat connu, gardé au redémarrage (NEW-29, ajouté le 2026-12-15, compatible) | 9 |
| `openUpdatePage` | - | `{}` ; ouvre dans le navigateur la page de la version `available` (adresse reconstruite par le backend, aucune adresse venue de l'interface) ; `notFound` si aucune version n'est annoncée (NEW-29, compatible) | 9 |
| `findSameAddress` | `{ id }` (capture en attente) | `{ found }` : le plus récent des autres téléchargements de la même adresse, au plus un (NEW-27, ajouté le 2026-12-14, compatible) | 9 |
| `confirmDownload` | `{ id, saveDir?, fileName? }` (téléchargement capturé en attente) | `DownloadSnapshot` | 3 |
| `cancelPending` | `{ id }` | `{}` (fichiers partiels supprimés) | 3 |
| `moveDownload` | `{ id, saveDir, fileName? }` | `DownloadSnapshot` | 3 |
| `openFile` | `{ id, confirmation?: "executableConfirmed" }` | `{}` ; un exécutable sans confirmation renvoie `confirmationRequired` | 7 |
| `openFolder` | `{ id? }` ou `{ category? }` (rien : dossier principal) | `{}` | 7 |
| `getSettings` / `updateSettings` | - / `{ settings: Settings }` | `Settings` (validés et normalisés) | 1 |
| `getToolsStatus` | - | `ToolsStatus` | 5 |
| `installTools` | - | `{}` (progression par événements `toolsProgress`) | 5 |
| `getBrowserStatus` | - | `{ hostRegistered, lastContact? }` | 4 |
| `exportDiagnostics` | - | `{ path }` (fichier caviardé, sans cookies) | 8 |
| `subscribe` | canal d'événements | flux de `BackendEvent`, qui commence par `resync` | 3 |
| `openWindow` | `{ kind, id? }` | `{}` (fenêtres : section 11) | 6 |
| `closeWindow` | - | `{}` (ferme la fenêtre qui appelle) | 6 |
| `takeWindowPayload` | - | `WindowPayload` ou `null` (données d'une fenêtre vidéo ou liens, remises une fois) | 6 |
| `simulateBrowserRequest` | `{ kind: "capture" \| "media" \| "links" }` | `{}` (mode simulation seulement) | 3 |

## 5. Événements (`BackendEvent`, union étiquetée par `type`)

| `type` | Contenu | Quand |
|---|---|---|
| `resync` | `{ downloads: DownloadSnapshot[] }` | premier message de `subscribe`, et après un retard trop grand : liste complète, tout le reste est à oublier |
| `downloadAdded` | `{ download: DownloadSnapshot }` | ajout confirmé |
| `downloadChanged` | `{ download: DownloadSnapshot }` | changement d'état, de nom, de dossier |
| `downloadRemoved` | `{ id }` | retrait |
| `progress` | `{ items: ProgressTick[] }` | au plus 10 fois par seconde, seulement les actifs |
| `downloadFinished` | `{ id }` | terminé (pour la fenêtre "Terminé") |
| `downloadFailed` | `{ id, failure: Failure }` | échec définitif (pour l'alerte d'échec) |
| `captureRequested` | `{ download: DownloadSnapshot, source: { pageTitle?, siteHost? } }` | le navigateur a confié un fichier : ouvrir la fenêtre de capture (le transfert a peut-être déjà commencé) |
| `mediaRequested` | `{ url, pageTitle?, suggestedName? }` | le navigateur demande la fenêtre vidéo |
| `linksRequested` | `{ links: { url, text? }[], pageTitle? }` | le navigateur envoie une liste de liens |
| `activateRequested` | `{}` | seconde instance lancée : ramener la fenêtre au premier plan |
| `toolsProgress` | `{ component, index, count, downloaded, total? }` | installation des outils vidéo |
| `settingsChanged` | `{ settings: Settings }` | réglages modifiés ailleurs (CLI, autre fenêtre) |
| `scheduleChanged` | `{ at? }` | départ programmé modifié, annulé ou passé (NEW-28, ajouté le 2026-12-14, compatible) |
| `updateAvailable` | `{ update: { version, test } }` | version plus récente trouvée par une vérification ; une fois par version et par session (NEW-29, ajouté le 2026-12-15, compatible) |

## 6. Types principaux (v0)

```ts
type DownloadStatus =
  | "pendingConfirmation" | "queued" | "connecting" | "downloading"
  | "retrying" | "paused" | "failed" | "completed";

type Category = "videos" | "music" | "documents" | "archives" | "programs" | "images" | "other";

interface DownloadSnapshot {
  id: string;
  displayName: string;          // nom du fichier, sinon titre de la vidéo, sinon nom tiré de l'adresse
  sourceHost: string;           // hôte seulement (jamais l'URL complète, qui peut contenir des jetons)
  unencrypted: boolean;         // adresse en http (donnée ou après redirections) : à signaler (T17)
  localNetwork: boolean;        // adresse de la machine ou du réseau local : à signaler (T31)
  kind: "file" | "media";
  category: Category;
  status: DownloadStatus;
  statusDetail?: string;        // en clair : "Fusion de la vidéo et de l'audio..."
  saveDir: string;
  fileName?: string;
  totalBytes?: number;          // absent si le serveur ne l'annonce pas
  downloadedBytes: number;
  speedBytesPerSecond?: number; // présent pendant le transfert
  etaSeconds?: number;
  resumable: boolean;           // donnée (le serveur accepte la reprise), pas un choix de comportement
  segments?: SegmentSnapshot[]; // fichiers directs seulement
  retryAt?: string;             // statut "retrying"
  failure?: Failure;
  createdAt: string;
  completedAt?: string;
}

interface SegmentSnapshot { start: number; end: number; downloaded: number; connection: number; }

interface ProgressTick {
  id: string;
  downloadedBytes: number;
  speedBytesPerSecond: number;
  etaSeconds?: number;
  segments?: SegmentSnapshot[];
}

type FailureKind =
  | "connection" | "timeout" | "server" | "busy" | "forbidden" | "notFound" | "disk" | "content";

interface Failure {
  kind: FailureKind;
  message: string;        // français, prêt à afficher
  serverDetail?: string;  // message du serveur, à afficher en texte brut
  attempts: number;
  keptBytes: number;      // ce qui est conservé pour une reprise
}

interface MediaOptions {
  quality: "best" | "2160" | "1440" | "1080" | "720" | "480" | "360" | "mp3" | "m4a";
  compatibility: "compatible" | "bestQuality";   // MP4 H.264+AAC ou meilleure qualité (MKV)
  subtitles: "none" | "embedFrEn";
  title?: string;
}

interface ApiError {
  code: "invalidInput" | "notFound" | "invalidTransition" | "diskFull" | "toolsMissing" | "busy"
      | "unavailable" | "confirmationRequired" | "internal";
  message: string;        // français, prêt à afficher ; jamais de détail interne
  fields?: string[];      // pour invalidInput : champs en cause
}
```

`Settings`, `MediaInfo`, `ToolsStatus`, `BrowserStatus`, `ClassifyResult` et les autres types : voir
les fichiers générés (source : `crates/tresse-api/src`). Les réglages reprennent ceux d'IDM-REA
(`DownloadSettings.cs`).

Vidéos en mode réel (phase 5, ajout compatible du 2026-12-01, `apiVersion` inchangée) :
- `analyzeMedia` installe d'abord les outils s'ils manquent (événements `toolsProgress` pendant ce
  temps), puis répond ; deux analyses tournent à la fois, une analyse récente (10 min) est resservie
  sans relancer yt-dlp. Erreurs : `invalidInput` (champ `url` : vidéo indisponible, privée, non
  reconnue... message traduit, sinon `yt-dlp : <message d'origine>`), `busy` (réseau, délai dépassé,
  trop d'analyses en cours : réessayer), `toolsMissing` (installation impossible), `unavailable`
  (vidéos non prises en charge ici : ligne de commande).
- `qualities` : `best`, puis les hauteurs jusqu'à la plus grande disponible, puis `mp3` et `m4a` ;
  libellés d'IDM-REA ("Full HD (1080p)"...) ; `estimatedBytes` calculé pour le format proposé par
  défaut (`mediaCompatibility` des réglages). Playlist : toutes les hauteurs, sans estimation.
- `qualitiesByFormat` (ajout compatible du 2026-12-14, `apiVersion` inchangée) : `{ compatible,
  bestQuality }`, les qualités et tailles de chaque format, pour que la fenêtre suive le choix du
  format. En `compatible`, les hauteurs s'arrêtent à la plus grande disponible en H.264 (yt-dlp prend
  d'abord le H.264 : une 4K en AV1 seulement donnerait du 1080p) ; sans H.264, toutes les hauteurs.
- `installTools` répond une fois les outils installés ; sous Linux, si ffmpeg manque (il vient de la
  distribution), erreur `toolsMissing` qui le dit. `getToolsStatus` : `installing` pendant
  l'installation ; version `système` pour le ffmpeg de la distribution.
- Une vidéo ajoutée sans outils attend leur installation : statut `connecting`, `statusDetail`
  "Installation des composants vidéo..." ; pendant le transfert, `statusDetail` donne l'étape
  ("Téléchargement de l'audio (2/2)", "Fusion de la vidéo et de l'audio...").
- `displayName` d'une vidéo : le nom du fichier une fois terminé, sinon le titre choisi, sinon celui
  de yt-dlp, sinon l'hôte. Échec : `failure.serverDetail` porte le message de yt-dlp (texte brut).

Liens copiés (phase 7, ajout compatible du 2026-12-01, `apiVersion` inchangée) :
- événement `clipboardLink { url, kind: "file" | "media", fileName? }` quand un lien de téléchargement
  est copié et que `monitorClipboard` est actif (règles d'IDM-REA, adresse déjà en cours exclue) ;
- `openWindow { kind: "ajouter", url? }` : la fenêtre Ajouter reçoit `takeWindowPayload` ->
  `{ type: "ajouter", urls }` (à l'ouverture, et au retour du focus si elle était déjà ouverte).

Adresse d'origine des fichiers (NEW-07, ADR-0015, ajout compatible du 2026-12-01) :
`Settings.recordOriginUrl` (booléen, `false` si absent) ; sous Linux, attributs étendus
`user.xdg.origin.url` et `user.xdg.referrer.url` (adresses sans identifiants ni paramètres) sur chaque
fichier terminé ; sans effet sous Windows (marque Web toujours posée). L'interface ne montre la case
que sous Linux (`getInfo().platform`).

Démarrage avec le système (phase 7, ajout compatible du 2026-12-01) : `Settings.startWithSystem`
(booléen, `false` si absent). L'application de bureau crée ou retire l'entrée de session à chaque
changement (mode réel seulement) ; lancée par la session (argument `--demarrage`), elle n'affiche pas
sa fenêtre principale.

Nouvelles versions (NEW-29, ajout compatible du 2026-12-15) : `Settings.checkUpdates` (booléen, `true`
si absent : vérification automatique au plus une fois par jour, sur l'API de GitHub du dépôt public) et
`Settings.testVersions` (booléen, `false` si absent : versions `X.Y.Z-beta.N` et pré-versions proposées).
Changer `testVersions` relance une vérification une minute plus tard. La simulation n'interroge rien
(`checkUpdate` y répond sans version disponible).

## 7. Exemples

Un téléchargement en cours (instantané) :

```json
{
  "id": "7f3c0d2e-5b1a-4c8e-9f60-2d4b8a1e9c33",
  "displayName": "debian-13-amd64-DVD-1.iso",
  "sourceHost": "cdimage.debian.org",
  "unencrypted": false,
  "localNetwork": false,
  "kind": "file",
  "category": "archives",
  "status": "downloading",
  "saveDir": "/home/exemple/Téléchargements/Tresse/Archives",
  "fileName": "debian-13-amd64-DVD-1.iso",
  "totalBytes": 4187593113,
  "downloadedBytes": 2899102924,
  "speedBytesPerSecond": 50541363,
  "etaSeconds": 25,
  "resumable": true,
  "segments": [
    { "start": 0, "end": 523449138, "downloaded": 523449139, "connection": 1 },
    { "start": 523449139, "end": 1046898277, "downloaded": 481573208, "connection": 2 }
  ],
  "createdAt": "2026-11-30T14:05:00Z"
}
```

Un échec définitif (événement) :

```json
{
  "type": "downloadFailed",
  "id": "c1d2e3f4-0000-4000-8000-000000000042",
  "failure": {
    "kind": "forbidden",
    "message": "Le serveur renvoie maintenant une page web au lieu du fichier : le lien a sans doute expiré.",
    "attempts": 3,
    "keptBytes": 18874368
  }
}
```

Une erreur de requête :

```json
{ "code": "invalidInput", "message": "Seules les adresses http et https sont prises en charge.", "fields": ["url"] }
```

## 8. Règles pour l'interface

- Rafraîchissement : appliquer les `progress` reçus (au plus 10 par seconde) ; ne pas animer entre deux
  valeurs.
- Grandes listes : `listDownloads` paginé (500 au plus) et liste virtualisée au-delà de quelques
  centaines de lignes.
- Sécurité : aucun `innerHTML` / `{@html}` / `dangerouslySetInnerHTML` avec une donnée du backend ;
  aucun lien cliquable construit à partir d'une URL reçue (demander au backend) ; CSP stricte et
  permissions minimales si Tauri (ADR-0002).
- Identité visuelle : `docs/visual-style.md` (jetons de couleur mesurés, typographie, formes) et
  `docs/identite/logo/` ; proposition, à adapter librement par le responsable du frontend.

## 9. Mode simulation (pour avancer sans le moteur)

Le mode simulation respecte ce contrat (T3.8, `crates/tresse-service/src/simulation`) : téléchargements
factices, sans écriture sur le disque. Depuis la phase 3 (2026-12-01), l'application démarre sur le
service réel (`crates/tresse-service/src/queue`) ; la simulation se demande par `TRESSE_SIMULATION` :
`demo` (23 éléments), `vide`, ou un nombre d'éléments (100 000 au plus) pour tester la virtualisation.
`getInfo` dit lequel tourne (`mode`). Un mot de
l'adresse choisit le comportement : `lent` (ou `slow`), `coupure`, `expire` (ou `echec`), `introuvable`
(ou `404`). La fenêtre principale propose de simuler une capture, une vidéo ou une liste de liens.

Dans un simple navigateur (`npm run dev`), l'interface utilise une imitation en TypeScript
(`src/lib/api/preview.ts`), chargée en développement seulement et absente du build.

## 10. Évolution du contrat

- Ajout compatible (champ facultatif, opération ou événement nouveau) : même `apiVersion`, note dans
  `CHANGELOG.md`.
- Changement incompatible : `apiVersion` + 1, PR relue par les deux côtés, types TypeScript régénérés
  dans la même PR, ce document mis à jour.

## 11. Fenêtres (Tauri)

Chaque fenêtre n'a que les commandes dont elle a besoin (`apps/tresse-desktop/src-tauri/capabilities/`,
une permission `allow-<commande>` par commande, aucune permission du noyau Tauri). Seul le backend crée
les fenêtres (`windows.rs`).

| Fenêtre (étiquette) | Adresse | Ouverte par | Particularités |
|---|---|---|---|
| `main` | `/` | lancement | liste complète, abonnement aux événements |
| `ajouter` | `/ajouter` | `openWindow`, Ctrl+N | une page vidéo seule ouvre le choix de qualité ; un lot, aucune fenêtre (UI-04) |
| `suivi-<id>` | `/suivi/<id>` | `openWindow`, téléchargement lancé seul | remplacée par "Terminé" à la fin (backend) |
| `termine-<id>` | `/termine/<id>` | backend (`downloadFinished`, réglage) | "Ne plus afficher" |
| `echec-<id>` | `/echec/<id>` | backend (`downloadFailed`, réglage) | Réessayer |
| `capture-<id>` | `/capture/<id>` | backend (`captureRequested`) | Télécharger, Plus tard (confirmé puis en pause), Annuler ; fermée sans choix (croix, Alt+F4) = Plus tard, décidé par le backend |
| `video-<n>` | `/video` | backend (`mediaRequested`) | données par `takeWindowPayload` |
| `liens-<n>` | `/liens` | backend (`linksRequested`) | données par `takeWindowPayload` ; vidéos avec les options des réglages |
| `reglages` | `/reglages` | `openWindow` | version dans le titre (UI-10) |
| `apropos` | `/apropos` | `openWindow` | |
