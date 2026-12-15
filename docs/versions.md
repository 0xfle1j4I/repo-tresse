# Versions des dépendances

Règle : aucune version publiée depuis moins de 72 heures (hook `rust-guard`, attaque d'août 2026 sur
crates.io). Chaque ajout est justifié en une ligne dans la PR et vérifié sur crates.io (nom exact,
auteur, dépôt, téléchargements, licence acceptée par `deny.toml`).

## Utilisées (2026-12-01)

| Crate | Version | Où | Pourquoi |
|---|---|---|---|
| anyhow | 1.0.105 | xtask | Erreurs avec contexte dans un outil (pas dans les bibliothèques) |
| serde_json | 1.0.154 | xtask, tresse-api, tresse-cli, tresse-service | Lecture de `cargo metadata` ; tests du contrat ; lignes `--json` de la CLI ; liste des sites vidéo partagée |
| serde | 1.0.229 | tresse-api, desktop | Sérialisation JSON du contrat (camelCase, unions étiquetées) |
| ts-rs | 12.0.1 | tresse-api | Export TypeScript du contrat (ADR-0008, T1.8) |
| tokio | 1.54.1 | tresse-service, tresse-engine, tresse-cli, desktop | Acteur du service, canaux, minuteries ; exécuteur de la CLI |
| uuid | 1.29.3 | tresse-service | Identifiants des téléchargements (v4) |
| jiff | 1.0.3 | tresse-service | Dates RFC 3339 en UTC (création, fin, prochaine tentative) |
| tauri | =2.12.7 | desktop | Fenêtres, IPC, barre système (ADR-0002) ; épinglé exactement : la 2.13.0 avait moins de 72 h |
| tauri-build | =2.7.6 | desktop (build) | Permissions `allow-<commande>` générées depuis la liste des commandes |
| tauri-plugin-opener | 2.7.3 | desktop | Ouvrir un fichier terminé ou son dossier (le fichier sélectionné) |
| url | 2.5.9 | tresse-core | `HttpUrl` : analyseur WHATWG (déjà tiré par Tauri ; accord du 2026-11-30) |
| thiserror | 2.0.21 | tresse-core, tresse-store, tresse-engine, tresse-service | Énumération d'erreurs de chaque crate (6.2) |
| unicode-normalization | 0.1.26 | tresse-core | Forme NFC des noms de fichiers (6.6) |
| proptest | 1.12.0 | tresse-core (tests) | Tests de propriétés |
| rusqlite | 0.43.0 (`bundled`, SQLite compilé : libsqlite3-sys 0.40.0) | tresse-store | Base d'état (ADR-0003) |
| tempfile | 3.27.0 | tresse-store, tresse-engine, tresse-service, tresse-cli (tests) | Dossiers temporaires des tests |
| reqwest | 0.13.5 (sans défauts ; `rustls` = aws-lc-rs + vérificateur du système, `system-proxy`) | tresse-engine | Client HTTP/1.1 de l'ADR-0004 |
| tokio-util | 0.7.20 | tresse-engine, tresse-service | `CancellationToken` (pause) |
| bytes | 1.12.2 | tresse-engine, testkit, tresse-service et tresse-cli (tests) | Blocs reçus sans copie |
| fs4 | 1.1.0 | tresse-engine | Espace disque libre (NEW-15) |
| hyper (server, http1), hyper-util (tokio), http-body-util | 1.13.0, 0.1.21, 0.1.5 | tresse-testkit | Faux serveur HTTP des tests |
| hmac, sha2 | 0.13.0 (2026-03-29), 0.11.1 (2026-10-12 ; 0.11.3 avait moins de 72 h, 0.11.2 retirée) | tresse-ipc | Poignée de main HMAC-SHA256 du canal local (NEW-10) ; tire ctutils 0.4.8 et cmov 0.5.4 (RustCrypto, comparaisons en temps constant) |
| getrandom | 0.4.3 (2026-06-17, déjà tirée par d'autres crates) | tresse-ipc | Secret local et défis du canal |
| windows-registry | 0.100.0 (2026-09-03 ; 0.101.0 avait moins de 72 h) | tresse-sys (Windows) | Clés HKCU de l'hôte natif (T4.4) ; tire windows-link, windows-result, windows-strings 0.100.0 |
| ts-rs (fonctionnalité `typescript`) | (déjà au contrat) | tresse-ipc, xtask | Types du protocole pour l'extension |
| serde, jiff | (déjà au contrat et au service) | tresse-store | Lecture des fichiers d'IDM-REA, dates `DateTimeOffset` |
| zip | 9.9.0 (2026-11-28 ; sans défauts, `deflate-flate2-zlib-rs`) | tresse-media | Archives de Deno et de ffmpeg, extraction bornée (NEW-12) ; flate2 et zlib-rs étaient déjà là ; tire constant_time_eq 0.6.2, typed-path 0.13.0, zeroize_derive 1.5.0 et nix 0.32.0 (Unix) |
| process-wrap | 11.0.0 (2026-11-24 ; `tokio1`, `process-group`, `job-object`, `creation-flags`, `kill-on-drop`) | tresse-media | Arbre de processus de yt-dlp tué à l'annulation (T5.2) ; tire futures 0.3.34 |
| toml | 1.2.3 (2026-11-25, déjà tirée par Tauri ; `parse`, `serde`, `std`) | tresse-media | Manifeste `tools.toml` des outils vidéo épinglés (ADR-0007) |
| sha2, tokio, tokio-util, uuid, jiff | (déjà au workspace) | tresse-media, xtask | Empreintes des outils, installation asynchrone, dates du manifeste |
| tracing, tracing-subscriber, tracing-appender | 0.1.44 (déjà tirée par Tauri), 0.3.23 (2026-03-13 ; `fmt`, `env-filter`, `std`, sans couleurs ni pont `log`), 0.2.5 (2026-04-17) | tresse-service, tresse-desktop | Journaux (6.8, NEW-14) : champs nommés, fichiers quotidiens gardés 7 jours ; tirent sharded-slab 0.1.7, thread_local 1.1.10, matchers 0.2.0, lazy_static 1.5.1 et symlink 0.1.0 (toutes MIT ou Apache-2.0) |
| xattr | 1.7.0 (2026-10-28 ; sans défauts) | tresse-engine (Linux), tresse-media (tests, Linux) | Adresse d'origine des fichiers (NEW-07, ADR-0015), option désactivée par défaut ; ne tire que sa propre crate (rustix 1.1.6 déjà au verrou) |
| x11rb | 0.14.0 (2026-07-16 ; sans défauts, `xfixes`) | tresse-sys (Linux) | Presse-papiers (UI-07) : sélection CLIPBOARD, changements par XFixes ; tire x11rb-protocol 0.14.0 et gethostname 1.1.0. arboard écartée : ses dépendances Windows (clipboard-win, error-code) sont sous BSL-1.0, absente de `deny.toml` |
| clipboard-win | 5.4.3 (2026-10-23 ; sans défauts, `std`) | tresse-sys (Windows) | Presse-papiers (UI-07, ADR-0016) : numéro de séquence, texte UTF-16 ; tire error-code 3.4.0 (2026-08-15) ; BSL-1.0, exceptions nommées dans `deny.toml` |

### Interface (npm, versions exactes, `package-lock.json`)

| Paquet | Version | Pourquoi |
|---|---|---|
| @tauri-apps/api | 2.12.5 | `invoke` et `Channel` (seule dépendance livrée) |
| @sveltejs/kit, @sveltejs/adapter-static | 3.4.1, 4.0.1 | SPA statique servie par Tauri |
| svelte, @sveltejs/vite-plugin-svelte | 5.59.2, 7.3.2 | Composants (runes) |
| vite | 8.4.0 | Serveur de développement et build |
| tailwindcss, @tailwindcss/vite | 4.3.5 | Jetons de l'identité, rayons à zéro |
| typescript, svelte-check | 6.0.3, 4.7.8 | Typage strict, avertissements bloquants |
| vitest | 5.1.2 | Tests unitaires (format, magasin, adresses, liens) |
| @tauri-apps/cli | 2.12.6 | `npm run tauri dev` / `build` |
| @fontsource-variable/bricolage-grotesque | 5.3.1 | Police de l'interface (OFL, refonte 2026-12-14 ; 5.3.2 écartée : moins de 72 h), aucune ressource distante |
| @fontsource/jetbrains-mono | 5.3.0 | Police technique (OFL), aucune ressource distante |

| axe-core | 4.14.1 (2026-11-16, MPL-2.0, sans dépendance) | Analyse d'accessibilité des tests de bout en bout (développement seulement, jamais livrée) |

Contrôles : `npm audit` (0 vulnérabilité le 2026-12-01) ; installation en CI par `npm ci --ignore-scripts`.

### Extension (npm, versions exactes, `extension/package-lock.json`)

| Paquet | Version | Pourquoi |
|---|---|---|
| typescript | 6.0.3 | Compilation (`tsc`, sans bundler, ADR-0010), même version que l'interface |
| @types/chrome | 0.3.9 (2026-11-27) | Types des API des extensions ; tire @types/har-format 1.2.16 |

Contrôles : `npm audit` (0 vulnérabilité le 2026-12-01). Tests : Deno (déjà installé sur le poste).

Chaîne d'outils : Rust 1.99.1 (`rust-toolchain.toml`).

Outils vidéo (téléchargés par l'application, épinglés dans `crates/tresse-media/tools.toml`) : yt-dlp
2026.11.23, Deno v2.9.8, ffmpeg `autobuild-2026-10-31-18-18` (Windows ; Linux : celui de la
distribution). Poste de développement pour `cargo xtask update-tools` : `curl`, `gpg`, `gpgv`.

### Actions GitHub (officielles, épinglées par SHA)

| Action | Version | Publiée le | Où |
|---|---|---|---|
| actions/checkout | v7.0.1 | 2026-07-20 | `ci.yml`, `release.yml` |
| actions/setup-node | v7.1.0 | 2026-10-08 | `ci.yml`, `release.yml` |
| actions/upload-artifact | v7.0.2 | 2026-10-07 | `release.yml` |
| actions/download-artifact | v8.0.2 | 2026-10-07 | `release.yml` |

## Prévues (vérifiées le 2026-11-30, à revérifier au moment de l'ajout)

| Crate | Dernière version vue | Date | Licence | Phase | Remarque |
|---|---|---|---|---|---|
| directories | 6.0.0 | 2025-01-12 | MIT OU Apache-2.0 | 1 | |
| hmac / sha2 | sha2 0.11.3 trop récente le 2026-11-30 | | MIT OU Apache-2.0 | 4 | prendre la version précédente si besoin |
| keyring | 4.2.0 | 2026-08-29 | MIT OU Apache-2.0 | 4 | cookies (NEW-01) |
| windows-registry | 0.100.0 | 2026-09-03 | MIT OU Apache-2.0 | 4 | clés HKCU |
| pgp | 0.21.1 | 2026-11-11 | MIT OU Apache-2.0 | 5 | non ajoutée : la signature GPG de yt-dlp est vérifiée par `cargo xtask update-tools` avec `gpgv` du poste (ADR-0007, mise en oeuvre) ; à reprendre seulement pour une mise à jour de yt-dlp depuis l'application |
| minisign-verify | 0.3.0 | 2026-09-25 | MIT | 9 | |
| librqbit | 9.1.0 | 2026-10-29 | Apache-2.0 | - | torrents reportés (ADR-0009) |

Outils (installés avec `--locked`, versions épinglées) : cargo-deny 0.20.2, cargo-audit 0.22.2 (CI) ;
cargo-fuzz 0.13.2 avec la chaîne nightly (fuzzing, accord du 2026-11-30), cargo-llvm-cov 0.9.2 avec le
composant llvm-tools (couverture) ; plus tard cargo-nextest, cargo-mutants (même accord, au besoin).

Fuzzing (`fuzz/`, espace de travail séparé, jamais livré) : libfuzzer-sys 0.4.13 (2026-06-04, licence
(MIT OU Apache-2.0) ET NCSA, celle de libFuzzer ; hors du périmètre de `cargo deny`, qui ne lit que
l'espace de travail principal).
