<p align="center">
  <img src="docs/identite/banniere-readme.png" alt="Tresse : plusieurs connexions, un seul fichier." width="100%">
</p>

<p align="center">
  <b>Gestionnaire de téléchargements pour Windows et Linux.</b><br>
  Plusieurs connexions par fichier, reprise après une coupure, vidéos et musique, capture depuis le navigateur.
</p>

<p align="center">
  <a href="#installer">Installer</a> &nbsp;|&nbsp;
  <a href="#extension-du-navigateur">Extension du navigateur</a> &nbsp;|&nbsp;
  <a href="#mettre-à-jour-ou-désinstaller">Mettre à jour</a> &nbsp;|&nbsp;
  <a href="#questions-fréquentes">Questions fréquentes</a>
</p>

<p align="center">
  <img src="docs/captures/fenetre-principale.webp" alt="Fenêtre principale de Tresse : liste des téléchargements, deux en cours avec leurs segments, vitesse totale 52 Mo/s" width="100%">
</p>

## Ce que fait Tresse

- **Plus rapide** : un fichier est téléchargé par plusieurs connexions à la fois (8 par défaut,
  jusqu'à 16), puis réassemblé.
- **Rien n'est perdu** : après une coupure du réseau, une erreur du serveur ou un redémarrage de
  l'ordinateur, le téléchargement reprend là où il s'était arrêté.
- **Vidéos et musique** : YouTube et les autres sites pris en charge par yt-dlp, avec le choix de la
  qualité, MP4 ou MKV, l'audio seul en MP3, les sous-titres et les playlists.
- **Depuis le navigateur** : l'extension envoie à Tresse les téléchargements de Chrome, Edge, Brave,
  Vivaldi, Chromium, Firefox et LibreWolf.
- **Rangé** : un dossier par catégorie (vidéos, musique, documents, archives, programmes, images),
  recherche, départ programmé à l'heure choisie, limite de vitesse. Copier un lien suffit : Tresse
  propose de le télécharger.

<table>
  <tr>
    <td width="33%" valign="top"><img src="docs/captures/suivi.webp" alt="Fenêtre de suivi : 81 %, 8 connexions tressées sur le même fichier, 48 Mo/s"></td>
    <td width="33%" valign="top"><img src="docs/captures/video.webp" alt="Fenêtre Télécharger une vidéo : choix 1080p, 720p, 480p ou audio seul, format MP4 ou MKV, sous-titres"></td>
    <td width="33%" valign="top"><img src="docs/captures/capture.webp" alt="Téléchargement détecté depuis le navigateur : nom du fichier et dossier modifiables, Télécharger ou Plus tard"></td>
  </tr>
  <tr>
    <td align="center"><sub>Suivi : 8 connexions sur un fichier</sub></td>
    <td align="center"><sub>Vidéo : qualité, format, sous-titres</sub></td>
    <td align="center"><sub>Capture depuis le navigateur</sub></td>
  </tr>
</table>

## Installer

Une commande à copier, puis Entrée. Le script télécharge la dernière version publiée ici, vérifie
son empreinte SHA-256, puis l'installe. Les deux scripts sont courts et lisibles avant de les lancer :
[install.ps1](install.ps1) (Windows), [install.sh](install.sh) (Linux).

### Windows 10 et 11

1. Ouvrez **PowerShell** : menu Démarrer, tapez `powershell`, puis Entrée. Une fenêtre ordinaire
   suffit, pas besoin de "Exécuter en tant qu'administrateur".
2. Collez cette ligne, puis Entrée :

```powershell
irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex
```

3. Tresse est dans le menu Démarrer.

<a href="docs/video/installation-windows.mp4"><img src="docs/video/installation-windows.jpg" alt="Vidéo de 2 min 20 : installer Tresse sur Windows avec PowerShell, ajouter l'extension à Edge, télécharger une première vidéo" width="560"></a>

**Pourquoi pas de droits administrateur ?** Tresse s'installe pour votre compte seulement, dans
`%LOCALAPPDATA%\Tresse` : rien n'est écrit dans `C:\Program Files` ni dans les réglages de
l'ordinateur. Les droits administrateur ne changent rien à l'antivirus : Microsoft Defender analyse
Tresse de la même façon avec ou sans eux. Le script ne désactive ni ne contourne aucune protection
de Windows.

### Linux

Debian, Ubuntu, Linux Mint, Fedora, Arch, Omarchy, Manjaro, openSUSE... sur PC 64 bits :

```sh
curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh
```

| Distribution | Ce que fait le script | Droits administrateur |
|---|---|---|
| Debian, Ubuntu, Linux Mint | installe le paquet `.deb` avec apt | oui, sudo demande votre mot de passe |
| Fedora | installe le paquet `.rpm` avec dnf | oui, sudo demande votre mot de passe |
| Arch, Omarchy, Manjaro, openSUSE, autres | installe Tresse dans `~/.local`, pour vous seul | seulement s'il manque des bibliothèques |

**Pourquoi sudo ?** Un paquet `.deb` ou `.rpm` s'installe pour tout l'ordinateur, et apt ou dnf
installent avec lui ce dont Tresse a besoin (WebKitGTK, GTK 3). Pour l'éviter, ajoutez `--archive` :
Tresse s'installe alors dans `~/.local`, et sudo n'est demandé que pour les bibliothèques manquantes.

```sh
curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh -s -- --archive
```

Tresse apparaît dans le menu des applications, rubrique Internet.

<a href="docs/video/installation-linux.mp4"><img src="docs/video/installation-linux.jpg" alt="Vidéo de 2 min 15 : installer Tresse sur Linux Mint avec le terminal, ajouter l'extension à Firefox, télécharger une première vidéo" width="560"></a>

## Extension du navigateur

Dans Tresse : **Réglages > Navigateur > Ajouter l'extension**, en face de votre navigateur. Tresse
ouvre le navigateur, copie ce qu'il faut coller et affiche les étapes :

- **Chrome, Edge, Brave, Vivaldi, Chromium** : collez dans la barre d'adresse la page copiée par
  Tresse (par exemple `edge://extensions`), activez le "Mode développeur", cliquez sur "Charger
  l'extension non empaquetée" (Edge : "Charger l'extension décompressée"), puis collez le chemin
  donné par Tresse.
- **Firefox** : Tresse ouvre la page `about:debugging` ; "Charger un module complémentaire
  temporaire...", puis collez le chemin donné par Tresse.
  À refaire après chaque redémarrage de Firefox, tant que l'extension n'est pas signée.
- **LibreWolf** : `about:config`, `xpinstall.signatures.required` sur `false`, puis "Installer un
  module depuis un fichier...".

L'icône Tresse du navigateur affiche alors "Relié à Tresse".

## Mettre à jour ou désinstaller

- **Mettre à jour** : relancez la même commande (sous Windows, quittez d'abord Tresse : icône de la
  zone de notification > Quitter Tresse). Tresse regarde aussi une fois par jour s'il existe une
  nouvelle version et vous le dit ; rien ne s'installe sans vous (Réglages > Général).
- **Désinstaller sous Windows** : Paramètres > Applications > Applications installées > Tresse >
  Désinstaller.
- **Désinstaller sous Linux** (vos réglages et vos téléchargements sont conservés) :

```sh
curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh -s -- --desinstaller
```

## Questions fréquentes

<details>
<summary><b>Windows affiche "Windows a protégé votre ordinateur"</b></summary>
<br>

Tresse n'est pas encore signé numériquement. Ce message (SmartScreen) apparaît quand on lance un
installateur téléchargé avec un navigateur ; la commande PowerShell ci-dessus ne le déclenche pas.
Si vous avez téléchargé l'installateur à la main : "Informations complémentaires", puis "Exécuter
quand même".
</details>

<details>
<summary><b>Faut-il désactiver l'antivirus ou ajouter une exclusion ?</b></summary>
<br>

Non, jamais. Sur Windows 11 à jour, Microsoft Defender ne signale ni l'installateur ni Tresse. Si
cela arrivait, gardez votre antivirus tel quel et signalez-le dans les
[Issues](https://github.com/0xfle1j4I/repo-tresse/issues) : le fichier sera soumis à Microsoft comme
faux positif.
</details>

<details>
<summary><b>"Smart App Control" bloque Tresse (Windows 11)</b></summary>
<br>

Smart App Control peut bloquer les applications qui ne sont pas encore signées, et les droits
administrateur n'y changent rien. Il est le plus souvent en mode évaluation ou désactivé ; s'il est
actif et bloque Tresse, la solution sûre est d'attendre la version signée. Le désactiver (Sécurité
Windows > Contrôle des applications et du navigateur) reste votre choix.
</details>

<details>
<summary><b>Où vont les fichiers téléchargés ?</b></summary>
<br>

Dans votre dossier Téléchargements, sous-dossier `Tresse`, rangés par catégorie (`Vidéos`,
`Archives`...). Pour changer : Réglages > Général > Dossier principal.
</details>

<details>
<summary><b>Installer à la main, ou sans installation</b></summary>
<br>

Les fichiers de chaque version sont sur la page des
[versions publiées](https://github.com/0xfle1j4I/repo-tresse/releases), avec `SHA256SUMS`
(vérifier : `sha256sum -c SHA256SUMS --ignore-missing`).

| Système | Fichier | Installation |
|---|---|---|
| Windows 10 ou 11 | `Tresse_<version>_x64-setup.exe` | double-clic, pour votre compte seulement |
| Windows, sans installation | `Tresse-<version>-portable.zip` | extraire, puis lancer `tresse-desktop.exe` |
| Debian, Ubuntu, Linux Mint | `Tresse_<version>_amd64.deb` | `sudo apt install ./Tresse_<version>_amd64.deb` |
| Fedora | `Tresse-<version>-1.x86_64.rpm` | `sudo dnf install ./Tresse-<version>-1.x86_64.rpm` |
| Autres Linux | `Tresse-<version>-linux-x86_64.tar.gz` | par `install.sh`, dans `~/.local` |
</details>

<details>
<summary><b>Version de test</b></summary>
<br>

Les nouveautés en avance, parfois moins stables. Linux, puis Windows :

```sh
curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh -s -- --test
```

```powershell
$env:TRESSE_TEST=1; irm https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.ps1 | iex
```

La version de test reste installée jusqu'à la version stable suivante (jamais de retour en arrière).
</details>

## Compiler soi-même

```sh
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse && cd tresse
./scripts/installer.sh                                            # Linux
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1   # Windows
```

Autres processeurs, Arch depuis les sources (`packaging/arch/PKGBUILD`) et dépannage :
[docs/installation.md](docs/installation.md).

---

<sub>
Aide et dépannage : <a href="docs/installation.md">docs/installation.md</a> &nbsp;|&nbsp;
Développer : <a href="docs/developpement.md">docs/developpement.md</a> &nbsp;|&nbsp;
Nouveautés : <a href="CHANGELOG.md">CHANGELOG.md</a> &nbsp;|&nbsp;
Crédits : <a href="docs/credits.md">docs/credits.md</a><br>
Projet de deux auteurs, réécriture en Rust d'IDM-REA. Code visible de tous, tous droits réservés
(pas encore de licence de réutilisation).
</sub>
