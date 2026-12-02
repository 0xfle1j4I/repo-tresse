# Documentation de Tresse

Tresse est la réécriture en Rust, pour Windows et Linux, d'IDM-REA (gestionnaire de téléchargements).
Projet personnel : backend par le propriétaire du dépôt, frontend par l'auteur d'IDM-REA (ADR-0013).

## Ordre de lecture

| Fichier | Contenu |
|---|---|
| `01-recherche.md` | Bonnes pratiques de sécurité, d'optimisation et de code, avec leurs sources |
| `02-identite.md` | Nom (Tresse, validé), logo (piste C, validé), couleurs, typographie, principes d'interface |
| `03-methodologie.md` | Le plan : architecture, répartition, phases 0 à 9, règles de code, sécurité, performance, tests, CI, risques |
| `04-comportements.md` | Le contrat de parité : 134 comportements, chacun lié à un test (`cargo xtask behaviors`) |
| `05-modele-de-menaces.md` | Actifs, sources de menace, 32 menaces avec parade et preuve |
| `06-contrat-backend-frontend.md` | Ce que le backend fournit à l'interface : opérations, événements, types, exemples |
| `adr/` | 14 décisions d'architecture (et le modèle `0000-modele.md`) |
| `installation.md` | Installer Tresse (paquets, depuis les sources), publier une version |
| `licences-tierces.md` | Notice des composants sous MPL-2.0, jointe aux paquets |
| `visual-style.md` | Bible de style : jetons de couleur mesurés, typographie, formes |
| `identite/logo/` | Logos SVG, figures, générateur |
| `versions.md` | Versions des dépendances vérifiées et règle des 72 heures |
| `perf.md` | Budgets et journal des mesures |
| `credits.md` | Ressources tierces et leurs licences |

## Décisions

| Sujet | Décision | Référence |
|---|---|---|
| Langage et découpage | Rust, workspace de 9 crates + 2 applications + xtask | ADR-0001 |
| Interface | Proposé : Tauri 2 + SvelteKit ; choix du responsable du frontend | ADR-0002, ADR-0013 |
| Stockage | SQLite (rusqlite), WAL, synchronous=FULL | ADR-0003 |
| HTTP | reqwest 0.13 + rustls, HTTP/1.1 forcé, redirections manuelles | ADR-0004 |
| Concurrence | Acteurs Tokio, annulation hiérarchique, écrivain disque séparé | ADR-0005 |
| Canal local | Socket Unix / tube nommé + poignée de main HMAC | ADR-0006 |
| Vidéos | yt-dlp, Deno, ffmpeg épinglés et vérifiés | ADR-0007 |
| Types partagés | ts-rs | ADR-0008 |
| Torrents | Hors v1 | ADR-0009 |
| Extension | TypeScript strict, sans bundler | ADR-0010 |
| Droits et licence | Projet personnel des deux auteurs, code visible, pas de licence de réutilisation | ADR-0011 |
| Distribution | NSIS, `.deb`, `.rpm` construits par la CI sur tag ; signature allégée tant que le projet est personnel | ADR-0012 |
| Exceptions Tauri | MPL-2.0 crate par crate, 4 avis "non maintenu" ignorés par identifiant | ADR-0014 |
| Backend / frontend | Séparés, contrat versionné (`tresse-api`) | ADR-0013 |
