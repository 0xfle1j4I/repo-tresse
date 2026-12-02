# ADR-0001 : Rust, un workspace de crates à responsabilité unique

- Statut : acceptée (complétée le 2026-11-30 : `tresse-api`, `tresse-testkit`, ADR-0013)
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
IDM-REA est écrit en C# / .NET 8 / WPF, donc limité à Windows. L'objectif est une version Windows et
Linux, en Rust (préférence du propriétaire). Le code d'origine est déjà séparé en trois projets (moteur,
hôte natif, interface) et cette séparation a fait ses preuves : 82 tests du moteur sans interface.

## Décision
Un workspace Cargo (édition 2024, résolveur 3) :

| Crate | Rôle | Dépendances autorisées |
|---|---|---|
| `tresse-core` | types du domaine, machine à états, politiques pures (segments, reprises, noms, catégories), messages d'erreur en français | `serde`, `thiserror`, `url`, `uuid` (aucune I/O, pas de Tokio) |
| `tresse-api` | contrat avec le frontend : types échangés, JSON camelCase, export TypeScript (ADR-0013) | `serde`, `ts-rs` (aucune dépendance interne) |
| `tresse-engine` | moteur HTTP multi-connexions, écriture disque, limiteur | core, `tokio`, `reqwest`, `bytes` |
| `tresse-store` | état persistant SQLite, migrations, import IDM-REA | core, `rusqlite` |
| `tresse-media` | yt-dlp / Deno / ffmpeg : installation vérifiée, arguments, processus, progression | core, engine |
| `tresse-ipc` | protocole navigateur et canal local (types, trames, client, serveur) | `serde`, `serde_json`, `hmac`, `sha2` |
| `tresse-sys` | intégration système : chemins, registre, manifestes, Mark-of-the-Web, espace disque | core ; seule crate où `unsafe` pourra un jour être autorisé (ADR dédiée) |
| `tresse-service` | orchestration (acteurs), API asynchrone utilisée par l'interface et la ligne de commande | toutes les crates ci-dessus sauf l'interface |
| `tresse-testkit` | faux serveur HTTP, faux yt-dlp, certificats de test | dev-dependency seulement |
| `apps/tresse-desktop` | interface (responsable : frontend, ADR-0013) ; si Tauri, commandes minces | api, service, ipc, sys |
| `apps/tresse-host` | hôte de messagerie native lancé par le navigateur | ipc seulement (binaire minuscule, démarrage rapide) |
| `apps/tresse-cli` | ligne de commande (tests manuels, scripts, utilisateurs avancés) | service |
| `xtask` | automatisation en Rust (contrôles d'architecture, version, empaquetage) | `anyhow`, `serde_json` |

Règles : `unsafe_code = "forbid"` sur tout le workspace, lints du modèle `rust-stack`, version de Rust
épinglée dans `rust-toolchain.toml`. Le sens des dépendances est vérifié en CI par `cargo xtask
check-layers` (lecture de `cargo metadata`) : core ne dépend jamais de Tokio ni de reqwest.

## Alternatives écartées
- Une seule crate : compile plus vite au début, mais mélange logique pure et I/O, rend les tests lents et
  empêche de garder l'hôte natif minuscule.
- Un découpage plus fin (une crate par fonctionnalité) : coût de maintenance sans gain pour ~15 000 lignes.

## Conséquences
- Logique pure testable sans réseau ni disque, en millisecondes.
- L'hôte natif ne tire ni Tokio ni reqwest : moins de code exposé au navigateur.
- Un changement d'API entre crates demande de toucher plusieurs `Cargo.toml` : accepté.

## Vérification
`cargo xtask check-layers` en CI ; taille du binaire `tresse-host` suivie (objectif < 2 Mo).
