# Développer Tresse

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

## État et responsables

Version d'essai 0.1.1 : moteur multi-connexions avec reprise, vidéos et musique (yt-dlp), extension
du navigateur, interface complète, paquets Windows et Linux. Restent la signature des paquets et la
publication de l'extension dans les boutiques. Plan complet : `docs/03-methodologie.md`.

| Partie | Responsable |
|---|---|
| Backend Rust (`crates/`, `apps/`, `xtask/`) | propriétaire du dépôt |
| Frontend (`apps/tresse-desktop/ui`) | proposition construite par le propriétaire (ADR-0002), reprise possible par l'auteur d'IDM-REA |
| Contrat entre les deux | `crates/tresse-api` et `docs/06-contrat-backend-frontend.md` |
