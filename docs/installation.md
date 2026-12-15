# Installer Tresse

Tresse est en cours de développement : les fichiers se téléchargent pour de vrai (file d'attente,
plusieurs connexions, reprise après coupure ou arrêt), la capture depuis le navigateur marche avec
l'extension, et les vidéos passent par yt-dlp (voir "Vidéos" plus bas). Pour essayer l'interface sans
rien télécharger : `TRESSE_SIMULATION=demo` (téléchargements factices, rien n'est écrit sur le disque).

## En bref

Linux (PC 64 bits), installation ou mise à jour en une ligne :

```sh
curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh
```

`install.sh` choisit le paquet de la distribution (.deb avec apt, .rpm avec dnf) ou, ailleurs (Arch,
Omarchy, openSUSE...), l'archive installée dans `~/.local` sans droits administrateur ; il compare le
fichier au `SHA256SUMS` de la version avant d'installer. Relancer la même commande met à jour.
Options, après `| sh -s --` : `--test` (version de test si elle est plus récente), `--archive`
(archive dans `~/.local` même avec apt ou dnf), `--desinstaller` (réglages et téléchargements gardés).
Il ne revient jamais à une version plus ancienne : une version de test installée reste jusqu'à la
stable suivante.

Windows 10 ou 11, dans PowerShell (installation pour vous seul, sans droits administrateur) :

```powershell
irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex
```

`install.ps1` télécharge l'installateur de la version, compare son empreinte au `SHA256SUMS`, puis
l'exécute sans questions ; Tresse doit être fermé. Version de test : `$env:TRESSE_TEST=1;` devant
la commande. Mêmes règles que sous Linux : relancer met à jour, jamais de retour en arrière.

| Système | Fichier | Installation |
|---|---|---|
| Windows 10 ou 11 | `Tresse_<version>_x64-setup.exe` | Double-clic. Installé pour vous seul, sans droits administrateur |
| Windows, sans installation | `Tresse-<version>-portable.zip` | Extraire, puis lancer `tresse-desktop.exe` |
| Debian, Ubuntu, Linux Mint | `Tresse_<version>_amd64.deb` | `sudo apt install ./Tresse_<version>_amd64.deb` |
| Fedora | `Tresse-<version>-1.x86_64.rpm` | `sudo dnf install ./Tresse-<version>-1.x86_64.rpm` |
| Arch, Omarchy, Manjaro, autres | `Tresse-<version>-linux-x86_64.tar.gz` | `install.sh` (ci-dessus), dans `~/.local` |
| Arch, depuis les sources | `packaging/arch/PKGBUILD` | `cd packaging/arch && makepkg -si` |
| Autres processeurs | depuis les sources | `./scripts/installer.sh` |

Les fichiers sont aussi sur la page des versions (https://github.com/0xfle1j4I/repo-tresse/releases),
avec `SHA256SUMS` ; vérifier un fichier téléchargé à la main : `sha256sum -c SHA256SUMS --ignore-missing`.

## Windows

- Le paquet n'est pas encore signé : SmartScreen peut afficher "Windows a protégé votre ordinateur".
  Cliquer sur "Informations complémentaires", puis "Exécuter quand même" (ADR-0012).
- WebView2, le moteur des fenêtres, est déjà présent sur Windows 10 et 11 ; s'il manque,
  l'installateur l'installe.
- Désinstaller : Paramètres > Applications > Tresse > Désinstaller (retire aussi le démarrage avec
  le système, valeur `Tresse` de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- Version portable (archive `.zip`) : tant que `tresse-portable.txt` reste à côté de
  `tresse-desktop.exe`, liste, réglages, outils vidéo et journaux sont rangés dans `donnees\` à côté
  de lui. L'extension du navigateur et "Démarrer avec le système" écrivent quand même dans le registre
  de l'utilisateur ; après avoir déplacé le dossier, relancer Tresse une fois.

## Linux

- Le `.deb` et le `.rpm` installent eux-mêmes leurs dépendances : WebKitGTK 4.1, GTK 3 et
  libayatana-appindicator (zone de notification). Pour l'archive générique, `install.sh` vérifie ces
  bibliothèques et lance la commande de la distribution s'il en manque (pacman, zypper, apt, dnf).
- Archive générique : programme et hôte du navigateur dans `~/.local/bin`, extension dans
  `~/.local/share/tresse-desktop/extension`, raccourci et icônes dans `~/.local/share` ; contenu
  détaillé en tête de `packaging/linux/archive.sh`.
- Tresse apparaît dans le menu des applications, rubrique Internet.
- Zone de notification : il faut un hôte StatusNotifier. Xfce, Cinnamon, KDE et Waybar en ont un ;
  sous GNOME, il faut l'extension AppIndicator.
- Réglages > Général > "Démarrer avec le système" (désactivé par défaut) : Tresse s'ouvre à
  l'ouverture de session, dans la zone de notification seulement. Sans zone de notification, relancer
  Tresse depuis le menu affiche sa fenêtre. L'entrée est `~/.config/autostart/tresse.desktop` (lue par
  GNOME, KDE, Xfce, Cinnamon) ; sous Hyprland ou Sway, elle n'est lue que si la session lance les
  entrées XDG (uwsm le fait, par `xdg-desktop-autostart.target`), sinon ajouter soi-même
  `exec-once = tresse-desktop --demarrage` (Hyprland) ou `exec tresse-desktop --demarrage` (Sway).
  Après `apt remove`, l'entrée restante est ignorée (`TryExec`) ; `installer.sh --desinstaller` la
  retire.
- Arch, Omarchy, Manjaro : `packaging/arch/PKGBUILD` construit Tresse depuis les sources
  (`makepkg -si` ; il faut `rustup` et `npm`). Copie locale modifiée :
  `TRESSE_SOURCE="git+file://$PWD/../..#branch=main" makepkg -si` dans `packaging/arch`.
- Désinstaller : `sudo apt remove tresse`, `sudo dnf remove tresse` ou `sudo pacman -R tresse`.
- Vérifié le 2026-11-30 sur Linux Mint 22.3 Xfce (machine virtuelle) : installation par apt, fenêtres
  principale, Ajouter, Suivi, Capture (fermée par la croix = Plus tard), Vidéo, Liens, Réglages et À
  propos, menu de la zone de notification, désinstallation. Terminé et Échec n'ont pas été déclenchées.

## Mettre à jour ou réinstaller

Installer une nouvelle version par-dessus l'ancienne remplace le programme et garde tout le reste :
liste des téléchargements, réglages, outils vidéo et fichiers déjà téléchargés. Rien à désinstaller
avant.

| Installation | Mettre à jour |
|---|---|
| Windows (installateur) | Lancer le nouveau `setup.exe`. Si Tresse est ouvert, l'installateur propose de le fermer ; "Désinstaller avant d'installer" (choix proposé) retire l'ancien programme, la case "Supprimer les données de l'application" reste décochée : ne pas la cocher |
| Windows (portable) | Quitter Tresse, extraire la nouvelle archive au même endroit (dossier `Tresse-portable`) en remplaçant les fichiers ; `donnees\` est gardé |
| Linux par `install.sh`, Windows par `install.ps1` | Relancer la même commande (`--test` ou `TRESSE_TEST` compris s'il avait servi) |
| Debian, Ubuntu, Mint, Fedora | `sudo apt install ./Tresse_<version>_amd64.deb` ou `sudo dnf install ./Tresse-<version>-1.x86_64.rpm` |
| Arch, Omarchy, Manjaro, Garuda | `git pull`, puis `cd packaging/arch && makepkg -si` |
| Depuis les sources | `git pull`, puis `./scripts/installer.sh` : il ferme Tresse s'il est ouvert (après confirmation) et le relance à la fin |

- Avec un paquet (Linux), un Tresse déjà ouvert reste l'ancienne version jusqu'à ce qu'on le quitte
  (zone de notification > Quitter Tresse) : un clic sur le raccourci ramène la fenêtre ouverte. Le
  paquet le rappelle à la fin de l'installation.
- Une seule installation à la fois : un Tresse installé depuis les sources (`~/.local`) passe avant
  le paquet dans le menu des applications, même s'il est plus ancien. Le script et les paquets le
  signalent ; pour garder le paquet : `./scripts/installer.sh --desinstaller` (réglages conservés).
- Revenir à une version plus ancienne n'est pas pris en charge : une base créée par une version plus
  récente n'est jamais modifiée par une plus ancienne, qui refuse alors de démarrer.

## Vidéos (yt-dlp, Deno, ffmpeg)

- Rien à faire à l'avance : à la première vidéo, Tresse télécharge yt-dlp et Deno (et ffmpeg sous
  Windows), environ 80 Mio sous Linux et 160 Mio sous Windows, puis les vérifie avant de les
  installer. On peut aussi les installer d'avance : Réglages > Vidéos > Installer les composants.
- Versions exactes, vérifiées par leur empreinte SHA-256 inscrite dans Tresse : jamais la "dernière
  version" du moment, jamais `yt-dlp -U`. Une nouvelle version de yt-dlp arrive avec une nouvelle
  version de Tresse (ADR-0007).
- Emplacement : `%LOCALAPPDATA%\app.tresse.desktop\outils` sous Windows,
  `~/.local/share/app.tresse.desktop/outils` sous Linux.
- Linux : ffmpeg vient de la distribution. Le `.deb` et le `.rpm` le recommandent (installé avec
  Tresse par apt et dnf) ; depuis les sources : `sudo apt install ffmpeg`, `sudo dnf install
  ffmpeg-free` ou `sudo pacman -S ffmpeg`. Sans ffmpeg, une vidéo se télécharge quand même, en un
  seul fichier, sans fusion ni conversion (pas de MP3).
- Vidéos réservées à un compte (âge, connexion) : Réglages > Vidéos > Cookies du navigateur, puis
  choisir le navigateur où l'on est connecté au site.

## Depuis les sources

### Linux

```sh
./scripts/installer.sh                 # vérifie, construit et installe Tresse pour vous
./scripts/installer.sh --dev           # prépare seulement l'environnement de développement
./scripts/installer.sh --verifier      # vérifie les prérequis sans rien modifier
./scripts/installer.sh --desinstaller  # retire Tresse (réglages et téléchargements conservés)
```

Le script vérifie les bibliothèques système et propose la commande qui les installe (pacman, apt
ou dnf, avec confirmation). Il construit ensuite Tresse en mode release, puis l'installe sans droits
administrateur : programme dans `~/.local/bin`, raccourci et icônes dans `~/.local/share`.

Prérequis :
- rustup : la version de Rust est épinglée par `rust-toolchain.toml` et installée au premier usage ;
- Node.js 22.17 ou plus, avec npm. Sous Ubuntu 24.04 et Mint 22, le paquet `nodejs` (18) est trop
  ancien : prendre Node.js sur https://nodejs.org/fr/download (nvm, fnm ou mise).

### Windows

Dans PowerShell, à la racine du dépôt :

```powershell
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1           # construit et installe
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1 -Dev      # environnement de développement
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1 -Verifier # vérifie seulement
```

Le script vérifie la présence des outils C++ de Microsoft, de Rust et de Node.js, et propose de les
installer avec winget (confirmation demandée ; les outils C++ demandent les droits administrateur).
Il construit ensuite l'installateur et l'exécute : installation pour l'utilisateur courant.

## Extension du navigateur (capture, comme IDM)

**Le plus simple** : Tresse > Réglages > Navigateur > "Ajouter l'extension à un navigateur". Tresse
liste les navigateurs installés (Chrome, Chromium, Brave, Edge, Vivaldi, Firefox, LibreWolf), se
déclare au navigateur choisi, l'ouvre (Firefox et LibreWolf : directement sur la bonne page ; famille
Chromium : l'adresse `chrome://extensions`, `brave://extensions`... est copiée, ces navigateurs
refusant de l'ouvrir depuis un autre programme), donne le chemin du dossier ou du fichier de
l'extension (à coller dans le sélecteur du navigateur, sans passer par le gestionnaire de fichiers)
et affiche les étapes. Vérifié le 2026-12-01 dans la VM Linux Mint avec
Firefox 160, Chromium et Brave : "Relié à Tresse" dans les trois. L'extension n'étant pas publiée
dans les boutiques (Chrome Web Store, Mozilla), le navigateur demande le mode développeur (Chromium)
ou un module temporaire (Firefox) ; la publication la rendrait installable en un clic, comme IDM.
Le chemin du fichier (ou du dossier) est copié, ou copiable par un bouton : dans le sélecteur de
fichiers du navigateur, Ctrl+L puis Ctrl+V et Entrée évitent de descendre dans `/usr`. Sous Windows :
même geste puis "Sélectionner un dossier" (famille Chromium) ; Firefox : Ctrl+V et Entrée dans "Nom
du fichier" (Ctrl+L viserait la barre d'adresse, qui ouvrirait le fichier dans une autre
application). Vérifié le 2026-12-15 dans une VM Windows 11 avec Edge, Chrome et Firefox 162 :
"Relié à Tresse" dans les trois.
Les paquets livrent l'extension avec l'application : `.deb` et `.rpm` dans
`/usr/lib/Tresse/extension`, paquet Arch dans `/usr/share/tresse-desktop/extension` (depuis
`pkgrel=2` : avant, l'extension manquait), installateur et archive portable Windows à côté du
programme. Rien à construire.

L'extension confie à Tresse les fichiers que le navigateur s'apprête à télécharger (une fenêtre demande
confirmation, le transfert commence déjà), ajoute le bouton "Télécharger cette vidéo" sur les lecteurs
et les menus "Télécharger le lien / tous les liens". Navigateurs : Chrome, Edge, Brave, Chromium,
Vivaldi, Firefox, LibreWolf. Les liens magnet et les fichiers .torrent restent au navigateur.

1. Installer Tresse (paquet, ou `./scripts/installer.sh`) puis **le lancer une fois** : il déclare son
   hôte de messagerie native (`tresse-host`) aux navigateurs installés, et le refait à chaque démarrage.
2. Construire l'extension (une fois, puis à chaque mise à jour) :
   ```bash
   cd extension
   npm ci --ignore-scripts
   npm run build        # résultat : extension/dist
   ```
3. Dans le navigateur, ouvrir `chrome://extensions` (Edge : `edge://extensions`, Brave :
   `brave://extensions`), activer le **mode développeur**, cliquer **Charger l'extension non empaquetée**
   et choisir le dossier `extension/dist`. L'identifiant affiché doit être
   `aaimkiidhabefibammcagilkccnncpbb` (fixé par la clé du manifeste : c'est lui que l'hôte autorise).
4. Cliquer sur l'icône de Tresse dans la barre du navigateur : "Relié à Tresse" confirme la liaison.
   Ensuite, un clic sur un lien `.zip`, `.iso`, `.exe`... ouvre la fenêtre de capture de Tresse ;
   Alt + clic laisse le navigateur télécharger lui-même.

**Firefox et LibreWolf** (Linux) : `npm run build` produit aussi `extension/tresse-firefox.xpi`
(manifeste Firefox, identifiant `tresse@app.tresse`). L'extension n'est pas signée par Mozilla : régler
`xpinstall.signatures.required` à `false` (`about:config`, ou `user.js` du profil), puis
`about:addons` > engrenage > **Installer un module depuis un fichier** ; vérifier dans l'onglet
Permissions que l'accès à tous les sites est accordé (sinon la fenêtre de l'extension propose
"Autoriser Tresse sur tous les sites" : sans cet accord, Firefox n'injecte le script de page que sur les
sites autorisés, et le bouton manque sur les lecteurs hébergés ailleurs). Sans ce réglage : `about:debugging` > Ce
Firefox > **Charger un module complémentaire temporaire** (`extension/dist-firefox/manifest.json`),
retiré à la fermeture. Tresse déclare son hôte là où ces navigateurs le cherchent réellement (mesuré
le 2026-12-01, même avec des profils en XDG) : `~/.librewolf/native-messaging-hosts/` pour LibreWolf,
`~/.mozilla/native-messaging-hosts/` pour Firefox (et LibreWolf), jamais dans `~/.config`.

Après une mise à jour de l'extension (`npm run build`), cliquer sur **Recharger** (flèche circulaire) sur
la carte de Tresse dans `chrome://extensions` : sans cela, Chromium peut garder l'ancien service worker
en cache, même après un redémarrage (constaté le 2026-12-01).

Si la liaison échoue ("Tresse introuvable") : relancer Tresse (il réécrit la déclaration), vérifier que
`tresse-host` est installé à côté de l'application, puis recharger l'extension. Sous Linux, la
déclaration est dans `~/.config/<navigateur>/NativeMessagingHosts/app.tresse.hote.json` ; sous Windows,
dans les clés `HKCU\Software\Google\Chrome\NativeMessagingHosts\app.tresse.hote` (et Edge, Chromium).
Publication sur le Chrome Web Store et Edge Add-ons : plus tard (phase 9), pour éviter le mode développeur.

Vous venez d'IDM-REA : voir `docs/migration-idm-rea.md` (reprise automatique au premier démarrage,
remplacement de l'extension, retrait de l'ancien hôte natif).

## Publier une version (mainteneurs)

1. `cargo xtask version X.Y.Z` (ou `X.Y.Z-beta.N` pour une version de test) écrit la version
   partout et date le CHANGELOG.
2. Tester les paquets avant le tag : Actions > release > "Run workflow" (artefacts du run),
   installation sur une machine propre (recette Windows et Linux).
3. Commiter, puis `scripts/publier-public.sh "Tresse X.Y.Z" vX.Y.Z` ; le workflow `release`
   construit les paquets sous Windows et Ubuntu 22.04 (archive Linux générique comprise), calcule
   `SHA256SUMS` et publie la version : "Latest" pour une stable (celle de `install.sh` et
   `install.ps1`), pre-release pour une version de test (`--test`). Le README ne porte aucun numéro
   de version : rien d'autre à mettre à jour.

Sans tag : Actions > release > "Run workflow" construit les paquets et les laisse 7 jours en
artefacts du run, sans créer de version.

## Pas encore (phase 9, ADR-0012)

Signature Windows, `SHA256SUMS` signé (minisign), mises à jour automatiques, AppImage (le bundler
télécharge pendant la construction des outils non épinglés), publication du PKGBUILD sur l'AUR
(dépôt public et licence d'abord, ADR-0011), SBOM et attestation de provenance.
