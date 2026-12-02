# Tresse

Plusieurs connexions, un seul fichier.

Gestionnaire de téléchargements multi-connexions pour Windows et Linux, réécriture en Rust d'IDM-REA :
téléchargements par segments avec reprise, vidéos et musique via yt-dlp, capture depuis le navigateur.
Projet personnel de deux auteurs. Code visible de tous, tous droits réservés : pas encore de licence
de réutilisation (ADR-0011).

## État

Version d'essai 0.1.1 : moteur multi-connexions avec reprise, vidéos et musique (yt-dlp), extension
du navigateur, interface complète, paquets Windows et Linux. Restent la signature des paquets et la
publication de l'extension dans les boutiques. Plan complet : `docs/03-methodologie.md`.

| Partie | Responsable |
|---|---|
| Backend Rust (`crates/`, `apps/`, `xtask/`) | propriétaire du dépôt |
| Frontend (`apps/tresse-desktop/ui`) | proposition construite par le propriétaire (ADR-0002), reprise possible par l'auteur d'IDM-REA |
| Contrat entre les deux | `crates/tresse-api` et `docs/06-contrat-backend-frontend.md` |

## INSTALLATION

Paquets tout faits sur la page des versions : [https://github.com/0xfle1j4I/repo-tresse/releases](https://github.com/0xfle1j4I/repo-tresse/releases).
Chaque bloc ci-dessous se copie d'un clic (bouton en haut à droite du bloc). Détails, désinstallation
et dépannage : `docs/installation.md`.

### Windows 10 et 11

Dans PowerShell : télécharger l'installateur, puis le lancer (installé pour vous seul, sans droits
administrateur).

```powershell
Invoke-WebRequest https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/Tresse_0.1.1_x64-setup.exe -OutFile Tresse_0.1.1_x64-setup.exe
.\Tresse_0.1.1_x64-setup.exe
```

Version d'essai non signée : si Windows affiche "Windows a protégé votre ordinateur", cliquer sur
"Informations complémentaires", puis "Exécuter quand même". Sans installation : archive
`Tresse-0.1.1-portable.zip` sur la page des versions.

### Debian, Ubuntu, Linux Mint

```sh
curl -fLO https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/Tresse_0.1.1_amd64.deb -fLO https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
sudo apt install ./Tresse_0.1.1_amd64.deb
```

### Fedora

```sh
curl -fLO https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/Tresse-0.1.1-1.x86_64.rpm -fLO https://github.com/0xfle1j4I/repo-tresse/releases/download/v0.1.1/SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
sudo dnf install ./Tresse-0.1.1-1.x86_64.rpm
```

### Arch, Omarchy, Manjaro (depuis les sources)

```sh
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse/packaging/arch
makepkg -si
```

### Depuis les sources, en une commande

Linux :

```sh
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse
./scripts/installer.sh
```

Windows (PowerShell) :

```powershell
git clone https://github.com/0xfle1j4I/repo-tresse.git tresse
cd tresse
powershell -ExecutionPolicy Bypass -File scripts\installer.ps1
```

### Ensuite : l'extension du navigateur

Dans Tresse : Réglages > Navigateur > "Ajouter l'extension" à côté du navigateur, puis suivre les
étapes affichées (Chrome, Edge, Brave : mode développeur et "Charger l'extension non empaquetée" ;
Firefox : module temporaire). Les vidéos ci-dessous montrent chaque étape.

### En vidéo : Windows, de l'installateur à une première vidéo (2 min)

https://github.com/user-attachments/assets/c1b199b9-0943-428e-a8b1-f83d6fe9c96b

Lecteur absent (hors de github.com) : [vidéo MP4](docs/video/installation-windows.mp4),
[affiche](docs/video/installation-windows.jpg).

Windows 10 et Google Chrome : installateur (SmartScreen, assistant en français), Réglages >
Navigateur > Ajouter l'extension, chargement dans `chrome://extensions`, puis "Télécharger cette
vidéo" sur YouTube, choix de la qualité, suivi et dossier des vidéos. Tournage et montage rejouables :
`video/installation-windows/`.

### En vidéo : Linux, de l'installation à une première vidéo (1 min 20)

https://github.com/user-attachments/assets/81cdaa9b-b60b-41c1-84cc-5403db7fab56

Lecteur absent (hors de github.com) : [vidéo MP4](docs/video/installation-linux.mp4),
[affiche](docs/video/installation-linux.jpg).

Linux Mint 22.3 et Firefox 160 : `sudo apt install ./Tresse_0.1.0_amd64.deb`, lancement depuis le
menu, Réglages > Navigateur > Ajouter l'extension (module temporaire fourni avec Tresse), puis
"Télécharger cette vidéo" sur YouTube, choix de la qualité et suivi du téléchargement.

Vidéo d'exemple des deux films : "Big Buck Bunny" (c) Blender Foundation, licence CC BY 3.0.

## Commandes

```sh
cargo check --workspace                       # compiler
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace                        # tests
cargo xtask check-layers                      # sens des dépendances entre crates (ADR-0001)
cargo xtask behaviors                         # catalogue des comportements contre les tests
cargo xtask ci                                # tout ce que fait la CI, en local
```

Prérequis : rustup (la version de Rust est épinglée dans `rust-toolchain.toml`), `cargo-deny` et
`cargo-audit` pour `cargo xtask ci`.

Interface (dans `apps/tresse-desktop/ui`, Node 22.17 ou plus ; `./scripts/installer.sh --dev` prépare
tout) :

```sh
npm ci --ignore-scripts                       # dépendances exactes du lockfile
npm run tauri dev                             # application de bureau (vrais téléchargements)
npm run dev                                   # interface seule dans un navigateur (backend imité)
npm run check && npm test && npm run build    # types, accessibilité, tests, build
cargo xtask types                             # régénérer les types du contrat après un changement Rust
```

Sous Linux, Tauri demande WebKitGTK 4.1, GTK 3, libayatana-appindicator, librsvg et libsoup 3 (paquets
`-dev` sous Debian ou Ubuntu ; `./scripts/installer.sh --verifier` dit ce qui manque). Mode simulation
(téléchargements factices, rien d'écrit sur le disque) : `TRESSE_SIMULATION=demo|vide|10000 npm run
tauri dev`.

## Organisation

| Dossier | Rôle |
|---|---|
| `crates/tresse-core` | Domaine sans entrée-sortie : types, états, règles, messages |
| `crates/tresse-api` | Contrat backend / frontend (types échangés) |
| `crates/tresse-engine` | Moteur HTTP multi-connexions, écrivain disque, limiteur |
| `crates/tresse-store` | État persistant SQLite, import d'IDM-REA |
| `crates/tresse-media` | yt-dlp, Deno, ffmpeg vérifiés |
| `crates/tresse-ipc` | Protocole navigateur, canal local authentifié |
| `crates/tresse-sys` | Intégration système |
| `crates/tresse-service` | Orchestration (acteurs), API pour l'interface et la CLI |
| `crates/tresse-testkit` | Outils de test |
| `apps/tresse-host` | Hôte de messagerie native |
| `apps/tresse-cli` | Ligne de commande |
| `apps/tresse-desktop` | Application de bureau : commandes Tauri (`src-tauri`) et interface SvelteKit (`ui`) |
| `xtask` | Automatisation du dépôt |
| `docs` | Méthodologie, ADR, comportements, menaces, contrat, identité |
