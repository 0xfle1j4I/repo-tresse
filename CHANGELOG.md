# Journal des modifications

Format : une section par version, la plus récente en haut ; les entrées décrivent ce qui change pour
l'utilisateur ou pour le contrat backend / frontend.

## Non publié

### Modifié
- Vidéo d'installation sous Windows refaite pour la 0.2.0 et ajoutée au README : la ligne à coller
  dans PowerShell (sans droits administrateur), l'extension dans Edge, une première vidéo.
- Vidéo d'installation sous Linux refaite pour la 0.2.0 et ajoutée au README : la ligne à coller
  dans le terminal (paquet `.deb` vérifié, mot de passe de sudo), l'extension dans Firefox, une
  première vidéo.

## 0.2.0 - 2026-12-15

### Corrigé
- Windows : l'extension du navigateur joint enfin Tresse sur un PC sans le redistribuable Visual
  C++ (tresse-host.exe ne démarrait pas : "Error when communicating with the native messaging
  host") ; le runtime est maintenant lié dans le programme, et la publication le vérifie.
- Réglages > Navigateur : chemin de l'extension affiché sans le préfixe `\\?\` de Windows ; "Copier le
  chemin" marche dès le premier clic après être revenu dans la fenêtre ; Edge : "Charger
  l'extension décompressée" (son libellé), Chrome et les autres : "non empaquetée".
- Windows : F5 et Ctrl+R ne rechargent plus l'interface (recherche et sélection perdues), Ctrl+P
  n'ouvre plus la boîte d'impression ; les raccourcis du navigateur intégré sont neutralisés dans
  toutes les fenêtres.
- Un téléchargement sans plan de segments (serveur sans plages, vidéo, capture coupée avant sa
  première progression enregistrée) revient après un redémarrage avec sa taille, au lieu de
  "Taille inconnue".
- Extension : sur le fil TikTok ("Pour toi", "Abonnements", "Explorer"), "Télécharger cette vidéo"
  envoyait l'accueil de TikTok ("Aucune vidéo ni musique reconnue") ; il envoie maintenant la vidéo
  affichée (EXT-26).
- Paquet Arch (Arch, Garuda, Manjaro, Omarchy) : l'extension du navigateur est construite et livrée
  (`/usr/share/tresse-desktop/extension`, `pkgrel=2`) ; avant, Réglages > Navigateur ne trouvait
  aucun fichier à charger.
- Réglages > Navigateur : "Ajouter l'extension" n'ouvre plus le gestionnaire de fichiers ; le
  chemin de l'extension est copié (bouton "Copier le chemin") et se colle dans le sélecteur du
  navigateur (Ctrl+L, Ctrl+V, Entrée), famille Chromium comprise.
- Réglages > Navigateur sous Windows : étapes adaptées au sélecteur de Windows (Firefox : chemin
  collé dans "Nom du fichier", Ctrl+L l'aurait ouvert dans une autre application ; Chrome, Edge :
  "Sélectionner un dossier" après Entrée).
- Première vidéo d'une session : l'analyse dispose de 5 minutes au lieu de 2. Juste après
  l'installation des outils vidéo, l'antivirus peut retenir longtemps leur premier lancement ;
  l'analyse finissait en "a pris trop de temps" et ne réussissait qu'au deuxième essai.

### Ajouté
- Installation en une ligne sous Linux :
  `curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh`
  (.deb, .rpm ou archive dans ~/.local selon la distribution, empreinte vérifiée ; attend la fin
  des mises à jour automatiques d'apt au lieu d'échouer ; `--test` pour la version de test,
  `--desinstaller`). Nouvelle archive Linux générique
  (`Tresse-<version>-linux-x86_64.tar.gz`) pour Arch, Omarchy, openSUSE et les autres.
- Windows, en une ligne dans PowerShell :
  `irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex`
  (dernier installateur, empreinte vérifiée, installation pour l'utilisateur seul).
- Nouvelles versions : Tresse vérifie une fois par jour s'il existe une version plus récente et
  l'annonce (bandeau de la fenêtre principale, À propos > Rechercher maintenant) ; rien n'est
  installé sans vous, "Voir la version" ouvre sa page. Réglages > Général : vérification
  désactivable, versions de test sur demande (contrat : `checkUpdate`, `openUpdatePage`, événement
  `updateAvailable`, réglages `checkUpdates` et `testVersions`, ajouts compatibles).
- Départ programmé : le bouton horloge de la fenêtre principale fait repartir, à l'heure choisie,
  tout ce qui est en pause ou en échec (gardé au redémarrage ; contrat : `getSchedule`,
  `setSchedule`, événement `scheduleChanged`, ajouts compatibles).
- Adresse déjà dans la liste : Ajouter le signale pendant la saisie et reprend le téléchargement en
  pause ou en échec au lieu d'en créer un second ; la fenêtre de capture propose "Reprendre
  celui-ci". Une adresse déjà téléchargée donne une nouvelle copie, signalée (contrat : opérations
  `findByAddress` et `findSameAddress`, ajouts compatibles).
- Coller (Ctrl+V) ou glisser un lien sur la fenêtre principale ouvre Ajouter avec cette adresse.
- Vidéos en "MP4 compatible" : plus de 4K ni de 2K proposées quand le résultat serait du 1080p (le
  H.264 s'arrête là) ; la liste des qualités suit le format choisi (contrat : champ facultatif
  `MediaInfo.qualitiesByFormat`).
- Nouvelle interface : palette graphite et or, police Bricolage Grotesque, coins arrondis, fenêtres
  redessinées ; Réglages > Apparence (police, taille du texte, densité de la liste).
- Fenêtre "Télécharger une vidéo" : bouton "Plus tard", qui ajoute la vidéo (ou les vidéos cochées
  d'une playlist) à la liste en pause, pour tout lancer plus tard.
- Mise à jour par-dessus une version installée, réglages et liste conservés
  (docs/installation.md, "Mettre à jour ou réinstaller") : `scripts/installer.sh` ferme Tresse
  s'il est ouvert (après confirmation) puis le relance, et signale une seconde installation dans
  `/usr` ; les paquets .deb, .rpm et Arch (`pkgrel=3`) rappellent de quitter le Tresse déjà ouvert
  et signalent une installation dans `~/.local` ; l'archive portable s'extrait dans un dossier
  `Tresse-portable` sans numéro de version, par-dessus l'ancien (dossier `donnees` gardé).
- Linux : SIGTERM (mise à jour, fin de session, arrêt du système) ferme Tresse comme "Quitter
  Tresse" (progression enregistrée, base fermée) au lieu d'un arrêt net.
- Sélection multiple dans la liste : cases à cocher (et "tout sélectionner" dans l'en-tête),
  Ctrl+clic, Maj+clic, Ctrl+A, Maj+flèches, Échap ; Reprendre, Pause, Retirer, Suppr et Espace
  agissent sur toute la sélection.
- Filtre "Fichiers absents" : les téléchargements terminés dont le fichier a été supprimé ou
  déplacé hors de Tresse, à retirer de la liste en une fois (commande `listMissingFiles`).
- Menu "Sélectionner" au-dessus de la liste : tout, aucun, inverser la sélection, ou un état (en
  cours, en pause, en échec, terminés, fichiers absents), parmi les lignes affichées.
- Clic droit sur la liste (ou touche Menu, Maj+F10) : ouvrir, ouvrir le dossier, reprendre, mettre en
  pause, tout sélectionner, retirer ; une ligne hors de la sélection devient la sélection.
- "N sélectionnés sur M" et "Désélectionner" toujours visibles, annoncés aux lecteurs d'écran.

### Modifié
- Fenêtre vidéo : au premier usage, l'installation des outils vidéo (yt-dlp, Deno, FFmpeg) affiche
  sa progression au lieu de rester sur "Analyse de la page..." pendant plusieurs minutes.
- Téléchargements plus économes : la connexion qui interroge le serveur sert aussi au transfert (un
  aller-retour de moins par fichier), mémoire bornée (3 téléchargements à 8 connexions : 186 Mio ->
  59 Mio), écriture durable sur le disque tous les 256 Mio au lieu de 64.
- Liste plus légère avec des milliers d'éléments : la progression ne recalcule plus la liste
  filtrée ni les compteurs (4 fois moins de travail par seconde à 10 000 éléments) ; un ajout ne
  retrie plus toute la liste.
- Réglages > Navigateur : le chemin de l'extension est affiché, copié pour Firefox et LibreWolf (ou
  copiable par un bouton) ; les étapes indiquent Ctrl+L, Ctrl+V, Entrée dans le sélecteur de
  fichiers au lieu de chercher le fichier dans `/usr`.
- Dates de la liste comme dans IDM : l'heure seule pour aujourd'hui, "Hier", "28 nov." cette
  année, "28/11/2025" avant ; la date complète s'affiche au survol.
- Textes de l'interface raccourcis (réglages, fenêtres, conseils d'échec, étapes de l'extension) ;
  les raccourcis clavier s'affichent comme des touches.

## 0.1.1 - 2026-12-02 (version d'essai)

### Modifié
- Les versions sont publiées directement (version d'essai), sans brouillon à valider à la main.
- README : section INSTALLATION en blocs de commandes à copier ; vidéo d'installation Windows.

### Corrigé (recette Windows 10 de la 0.1.0)
- Fenêtres du service (capture, vidéo, liens, suivi, Terminé) : ouverture asynchrone, sans fenêtre
  blanche bloquée, et au premier plan au lieu de derrière le navigateur ou la fenêtre principale.
- Firefox : l'application lancée par l'hôte natif ne meurt plus à la fin de l'échange (sortie du job
  object du navigateur).
- Fenêtre de capture : taille du fichier affichée dès le premier octet reçu ; capture finie avant la
  confirmation : fenêtre "Terminé" au lieu d'un suivi figé.
- Barre d'état et réglages : "relié" seulement après un contact réel de l'extension, "extension en
  attente" sinon.
- Police : la ligature de "640x360" en signe de multiplication est coupée.
- Désinstallation : clé de l'hôte natif de Firefox, manifeste Firefox et dossier d'installation vide
  retirés.

## 0.1.0 - 2026-12-02 (version d'essai)

### Ajouté
- Phase 0 (fondations) : workspace Rust (9 crates, hôte natif, ligne de commande), `cargo xtask`
  (`check-layers`, `behaviors`, `ci`), CI Linux et Windows, documentation (méthodologie, 13 ADR,
  134 comportements, modèle de menaces, contrat backend / frontend v0, identité).
- Contrat v0 dans `tresse-api` (T1.8) : types exportés en TypeScript par `cargo xtask types`, avec la
  constante `API_VERSION` ; la CI vérifie qu'ils sont à jour (`types --check`).
- Mode simulation du service (T3.8) : téléchargements factices, scénarios `demo`, `vide` ou N éléments,
  capture, vidéo et liens simulés, installation des outils vidéo simulée.
- Application de bureau (`apps/tresse-desktop`, Tauri 2 + SvelteKit 3) sur le mode simulation :
  fenêtre principale, Ajouter, Suivi, Terminé, Échec, Capture, Vidéo, Liens, Réglages, À propos, barre
  système ; une capacité par fenêtre, CSP stricte, aucune ressource distante.

- Installation : workflow `release` (sur tag `vX.Y.Z`) qui construit l'installateur Windows NSIS (par
  utilisateur, sans droits administrateur), le `.deb` et le `.rpm`, avec `SHA256SUMS`, en brouillon de
  version ; scripts `scripts/installer.sh` (Linux) et `scripts/installer.ps1` (Windows) pour installer
  depuis les sources ou préparer l'environnement de développement (`docs/installation.md`).
- Paquets Linux : dépendance à libayatana-appindicator déclarée (zone de notification), raccourci
  dans la rubrique Internet, notice des licences tierces jointe.

- Phase 1 terminée (domaine, réglages, persistance) :
  - `tresse-core` : types validés à la construction (T1.1), noms de fichiers nettoyés (T1.2, fuzzing
    d'une heure), machine à états (T1.3), classement des erreurs, reprises, rangement, plan et découpage
    des segments (T1.4), réglages avec lecture tolérante et validation stricte (T1.5) ;
  - `tresse-store` : base SQLite sur un fil dédié, migrations, base abîmée mise de côté, lignes
    illisibles ignorées (T1.6), import des données d'IDM-REA sans les cookies (T1.7).

- Phase 2 (moteur HTTP) :
  - `tresse-engine` : HTTP/1.1, redirections suivies à la main (10 au plus, en-têtes sensibles retirés
    hors de l'origine), sonde, nom tiré de `Content-Disposition`, connexions multiples avec reprise par
    segment (`If-Range`), découpage dynamique, écritures positionnelles synchronisées avant d'être
    comptées, espace disque vérifié, nom final réservé sans écraser, Mark-of-the-Web sous Windows,
    limite de vitesse globale ;
  - `tresse-cli get <adresse>` : téléchargement en ligne de commande, reprenable même après un arrêt
    brutal.

- Phase 7 (intégration système, en cours) : un lien de téléchargement copié (fichier ou page vidéo)
  fait apparaître un bandeau "Télécharger" dans la fenêtre principale, qui ouvre Ajouter prérempli
  (réglage "Surveiller le presse-papiers", actif par défaut comme dans IDM-REA ; Linux d'abord, X11
  et Wayland par XWayland). Le texte copié n'est jamais enregistré.
- Phase 8 (durcissement, en cours) : journaux (`journaux/tresse.<date>.log` dans le dossier local de
  l'application, 7 jours gardés) avec adresses épurées, jamais de cookies, d'identifiants ni de
  paramètres (NEW-14) ; aucun port réseau entrant vérifié par un test (NEW-19) ; cinq nouvelles
  cibles de fuzzing (trames natives, canal local, JSON des requêtes, fichiers d'empreintes, import
  d'IDM-REA) et script de campagne `fuzz/campagne.sh` ; banc d'endurance (tours de 200
  téléchargements avec fautes au hasard, fichiers vérifiés, mémoire stable) et tests de chaos (file
  tuée à répétition puis relancée, disque plein avant et pendant un téléchargement). `tresse-cli lot`
  relancé sur le même dossier reprend ses téléchargements au lieu de les ajouter une seconde fois.
- Marque Web (ADR-0015) : posée sur le fichier partiel avant qu'il prenne son nom final (aucun
  instant sans marque), pour le moteur HTTP comme pour yt-dlp. Linux : réglage "Noter l'adresse
  d'origine des fichiers" (désactivé par défaut), attributs `user.xdg.origin.url` et
  `user.xdg.referrer.url` sans identifiants ni paramètres (NEW-07).
- Réglage "Démarrer avec le système" (désactivé par défaut) : Tresse s'ouvre à l'ouverture de
  session, dans la zone de notification seulement (entrée `~/.config/autostart/tresse.desktop` sous
  Linux, valeur `Run` du registre de l'utilisateur sous Windows ; retirées à la désinstallation).
- Phase 6 (interface) : tests de bout en bout (`apps/tresse-desktop/e2e/`, WebKitWebDriver) sur 12
  parcours, avec analyse d'accessibilité axe-core de chaque fenêtre et surveillance de la CSP.
  Accessibilité corrigée : titre de chaque fenêtre, liste et contenus défilants atteignables au
  clavier, repères `main` et `h1` dans la fenêtre principale ; Échap vaut "Plus tard" dans la fenêtre
  de capture.
- Phase 5 (vidéos) : `tresse-media` installe yt-dlp, Deno et ffmpeg (Windows) depuis des
  versions épinglées et vérifiées (SHA-256 compilés dans l'application, signature GPG de yt-dlp
  contrôlée à chaque mise à jour du manifeste par `cargo xtask update-tools`, jamais `yt-dlp -U`),
  lance yt-dlp sans shell et sans fenêtre (arbre de processus arrêté avec lui), lit sa progression,
  analyse vidéos et playlists, traduit ses erreurs ; le fichier final porte le titre de la vidéo et
  n'écrase jamais un fichier existant. Sous Linux, ffmpeg vient de la distribution (recommandé par
  le .deb et le .rpm). Dans l'application : fenêtre vidéo et "Ajouter" analysent pour de vrai,
  composants installés à la première vidéo (ou depuis Réglages > Vidéos), vidéos dans la file avec
  leur étape (fusion, conversion), nouvelles tentatives après une coupure, reprise après redémarrage.
- Phase 4 (navigateur) : extension pour Chrome, Edge, Brave, Chromium et Vivaldi (`extension/`, à
  charger en mode développeur, `docs/installation.md`). Les fichiers cliqués dans le navigateur passent
  par la fenêtre de capture de Tresse (le transfert commence aussitôt), avec les cookies et l'agent du
  navigateur, gardés en mémoire seulement ; bouton "Télécharger cette vidéo", menus des liens, flux vidéo
  repérés ; Alt + clic laisse le navigateur faire. Hôte natif `tresse-host` installé et déclaré aux
  navigateurs automatiquement ; canal local réservé à l'utilisateur, avec preuve mutuelle (HMAC).
  Relancer Tresse ramène la fenêtre déjà ouverte (instance unique). Les liens magnet et les .torrent
  restent au navigateur. "Navigateur : relié" et le dernier contact reflètent l'état réel.
- Phase 3 (service et file d'attente) : l'application télécharge pour de vrai. File d'attente avec
  limite de téléchargements simultanés, nouvelles tentatives automatiques après une erreur passagère,
  pause et reprise sans perte, changement de dossier ou de nom pendant le transfert, capture qui
  attend la confirmation hors de la liste, déplacement d'un fichier déjà terminé, arrêt propre à la
  fermeture, reprise de la liste au redémarrage (rien ne repart tout seul). Messages d'échec en
  français avec leur cause (erreur 404, disque plein...). La simulation reste disponible
  (`TRESSE_SIMULATION=demo`).

- Migration depuis IDM-REA (Windows) : au premier démarrage, Tresse reprend la liste des
  téléchargements et les réglages de `%LOCALAPPDATA%\DownloadManager` (jamais les cookies ni les
  torrents, sans rien modifier) et affiche un récapitulatif ; guide `docs/migration-idm-rea.md`.
- Avertissements dans la fenêtre de capture : connexion non chiffrée (http) et adresse de la
  machine ou du réseau local, y compris atteinte par redirection.
- Extension : tests du service worker contre une API chrome simulée (application injoignable :
  le navigateur garde son téléchargement, EXT-24 ; Alt + clic ; messages d'une autre extension).
- Vidéos plus vite : l'analyse anticipée (titre et qualités) démarre dès l'ouverture d'une page
  vidéo d'un site connu, sans cookies et jamais vers le réseau local ; un clic pendant cette analyse
  la rejoint au lieu d'en lancer une seconde (avant : environ 8 s d'attente après le clic sur
  YouTube, dont 2 s de démarrage de yt-dlp et 2,4 s de calcul de son défi JavaScript).
- Bouton "Télécharger cette vidéo" sur plus de lecteurs : vidéo repérée sous le pointeur même
  recouverte par les commandes, cachée dans un shadow DOM (ouvert ou fermé), ou dans un iframe
  d'un autre site ; vérifié dans LibreWolf (ancienne version : aucun bouton).
- Les téléchargements se font dans un dossier de travail de l'application (`temp`, ADR-0017) : les
  dossiers Vidéos, Programmes... ne voient plus que les fichiers terminés (comme IDM).
- Réglages > Navigateur : "Ajouter l'extension à un navigateur" liste les navigateurs installés
  (Chrome, Chromium, Brave, Edge, Vivaldi, Firefox, LibreWolf), indique si Tresse leur est déclaré,
  et pour chacun ouvre sa page d'extensions, montre l'extension à charger et affiche les étapes ;
  l'extension est installée avec l'application.
- Linux : les fenêtres secondaires (vidéo, capture, ajout...) ont une taille fixe ; sous Hyprland ou
  Sway, elles flottent au centre de l'écran au lieu de se ranger à côté de la fenêtre en cours.
- Firefox et LibreWolf : "Autoriser Tresse sur tous les sites" ouvre une page dans un onglet, qui
  reste ouverte pendant la demande du navigateur (la fenêtre de l'extension, elle, se fermait).
- Lecteur encore vide (le flux n'est demandé qu'à la lecture) : "Télécharger cette vidéo" affiche
  "Lancez la lecture : Tresse attend le flux..." et envoie le flux à Tresse dès qu'il passe (30 s au
  plus), au lieu d'envoyer la page du lecteur que yt-dlp ne reconnaît pas.
- Firefox et LibreWolf : la fenêtre de l'extension signale l'accès aux sites non accordé (Manifest V3
  hors catalogue) et le demande en un clic ; sans lui, le bouton manquait sur les lecteurs en iframe.
- Extension pour Firefox et LibreWolf (`tresse-firefox.xpi`) : l'application y déclare son hôte
  (dossiers XDG et historiques sous Linux, clés Mozilla et LibreWolf sous Windows).
- Surveillance du presse-papiers sous Windows (lien copié : bandeau "Télécharger"), comme sous
  Linux ; le contenu n'est lu que lorsqu'il change et que le réglage est actif (ADR-0016).
- Archive portable pour Windows (`Tresse-<version>-portable.zip`) : données rangées à côté du
  programme tant que `tresse-portable.txt` est présent ; paquet Arch (`packaging/arch/PKGBUILD`).
- Icônes en 16, 48 et 64 px pour les menus et barres des bureaux Linux ; `scripts/icones.sh`
  régénère toutes les icônes depuis le logo.
- Les paquets (`setup.exe`, `.deb`, `.rpm`, archive portable) contiennent l'extension (Chromium,
  Firefox et `tresse-firefox.xpi`) : sous Linux dans `/usr/lib/Tresse/extension`.
- Vidéo d'installation sous Linux dans le README (`docs/video/installation-linux.mp4`), tournage et
  montage rejouables (`video/installation-linux/`).

### Corrigé
- Disque plein pendant un téléchargement : le message dit "le disque est plein : libérez de la place,
  puis reprenez le téléchargement" au lieu de "base d'état : erreur SQLite" (la base d'état, sur le
  même disque, échouait la première).
- Un téléchargement interrompu brutalement (processus tué, coupure de courant) reprend là où il en
  était : la base enregistre maintenant la taille avec la progression (avant, il repartait du
  début). Le test des arrêts brutaux exige désormais des reprises effectives.
- Un fichier terminé juste avant un arrêt brutal (renommé, mais pas encore noté comme terminé) n'est
  plus téléchargé une seconde fois sous le nom "nom (1)" : la relance le reconnaît à côté de son
  fichier partiel disparu, à la taille prévue.
- `tresse-cli get` relancé sur un fichier déjà téléchargé (même tué juste après la fin) répond
  aussitôt au lieu de le télécharger à nouveau sous "nom (1)".

### Changé
- L'application démarre sur le service réel ; la simulation se demande par `TRESSE_SIMULATION`.
- Fenêtre de capture fermée sans choix (croix, Alt+F4) : traitée comme "Plus tard" (confirmée puis en
  pause), rien de ce qui est déjà reçu n'est perdu.
- `npm run tauri` fonctionne depuis `apps/tresse-desktop/ui` (la CLI Tauri ne trouvait pas `src-tauri`).
- `cargo deny` : MPL-2.0 autorisée pour 5 crates tirées par Tauri et 4 avis "non maintenu" ignorés par
  identifiant, avec raison (ADR-0014).

### Contrat
- `getInfo` porte `import` (facultatif) : récapitulatif des données d'IDM-REA reprises au premier
  démarrage (ajout compatible).
- `DownloadSnapshot` porte `unencrypted` et `localNetwork` (ajout compatible, absents = `false`) :
  la fenêtre de capture avertit d'une connexion non chiffrée et d'une adresse du réseau local,
  y compris atteinte par redirection ; le Suivi indique la connexion.
- `classifyLink` renvoie aussi `category` et `fileName` (nom nettoyé par le backend) : ajout compatible,
  utilisé par la fenêtre Liens.
- Opérations de fenêtres (`openWindow`, `closeWindow`, `takeWindowPayload`), `getDownload`,
  `simulateBrowserRequest`, événement `resync`, codes `unavailable` et `confirmationRequired`.
