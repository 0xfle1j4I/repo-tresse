<p align="center">
  <img src="docs/identite/banniere-readme.png" alt="Tresse : plusieurs connexions, un seul fichier." width="100%">
</p>

<p align="center">
  <b>Le gestionnaire de téléchargements qui tresse plusieurs connexions en un seul fichier.</b><br>
  Windows et Linux. Vidéos et musique. Capture depuis le navigateur.
</p>

<p align="center">
  <a href="#installation"><b>Installer</b></a> &nbsp;|&nbsp;
  <a href="#en-vidéo"><b>Voir en vidéo</b></a> &nbsp;|&nbsp;
  <a href="https://github.com/0xfle1j4I/repo-tresse/releases"><b>Versions</b></a> &nbsp;|&nbsp;
  <a href="docs/installation.md"><b>Aide</b></a>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/captures/fenetre-video.png" alt="Fenêtre Télécharger une vidéo : choix de la qualité, de 360p à 4K, ou audio seul en MP3"></td>
    <td width="50%"><img src="docs/captures/fenetre-suivi.png" alt="Fenêtre de suivi : 44 %, 5,8 Mo/s, reprise possible"></td>
  </tr>
  <tr>
    <td align="center"><sub>Une vidéo : la qualité au choix, ou juste le MP3</sub></td>
    <td align="center"><sub>Le suivi : vitesse, temps restant, reprise</sub></td>
  </tr>
</table>

## Pourquoi Tresse

<table>
  <tr>
    <td width="50%"><b>Plus vite</b><br>Le fichier est découpé en morceaux téléchargés en parallèle, puis réassemblé.</td>
    <td width="50%"><b>Sans rien perdre</b><br>Coupure, veille, redémarrage : le téléchargement reprend là où il s'était arrêté.</td>
  </tr>
  <tr>
    <td><b>Vidéos et musique</b><br>YouTube et des centaines de sites, de 360p à 4K, ou l'audio seul en MP3.</td>
    <td><b>Depuis le navigateur</b><br>Chrome, Edge, Brave et Firefox envoient leurs téléchargements à Tresse.</td>
  </tr>
</table>

## INSTALLATION

**Windows 10 et 11** : dans PowerShell (installé pour vous seul, sans droits administrateur).

```powershell
$v = "https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1"
Invoke-WebRequest "$v/Tresse_0.1.1_x64-setup.exe" -OutFile Tresse_0.1.1_x64-setup.exe
.\Tresse_0.1.1_x64-setup.exe
```

**Debian, Ubuntu, Linux Mint**

```sh
v=https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1
curl -fLO $v/Tresse_0.1.1_amd64.deb
sudo apt install ./Tresse_0.1.1_amd64.deb
```

<details>
<summary><b>Fedora, Arch, depuis les sources, vérifier les fichiers</b></summary>

Fedora :

```sh
v=https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1
curl -fLO $v/Tresse-0.1.1-1.x86_64.rpm
sudo dnf install ./Tresse-0.1.1-1.x86_64.rpm
```

Arch, Omarchy, Manjaro :

```sh
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse/packaging/arch
makepkg -si
```

Depuis les sources (Linux, puis Windows dans PowerShell) :

```sh
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse
./scripts/installer.sh
```

```powershell
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1
```

Vérifier un paquet téléchargé :

```sh
curl -fLO https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
```

</details>

**Ensuite**, dans Tresse : Réglages > Navigateur > **Ajouter l'extension**, puis suivre les étapes.

> Version d'essai non signée. Si Windows affiche "Windows a protégé votre ordinateur" :
> "Informations complémentaires", puis "Exécuter quand même".

## En vidéo

<details open>
<summary><b>Windows</b> : de l'installateur à une première vidéo (2 min)</summary>

https://github.com/user-attachments/assets/c1b199b9-0943-428e-a8b1-f83d6fe9c96b

</details>

<details>
<summary><b>Linux</b> : du paquet à une première vidéo (1 min 20)</summary>

https://github.com/user-attachments/assets/81cdaa9b-b60b-41c1-84cc-5403db7fab56

</details>

---

<sub>
Aide et dépannage : <a href="docs/installation.md">docs/installation.md</a> &nbsp;|&nbsp;
Développer : <a href="docs/developpement.md">docs/developpement.md</a> &nbsp;|&nbsp;
Crédits : <a href="docs/credits.md">docs/credits.md</a><br>
Projet de deux auteurs, réécriture en Rust d'IDM-REA. Code visible de tous, tous droits réservés
(pas encore de licence de réutilisation). Vidéo d'exemple : "Big Buck Bunny" (c) Blender Foundation,
CC BY 3.0.
</sub>
