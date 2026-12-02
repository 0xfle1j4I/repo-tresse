# ADR-0008 : Types partagés Rust -> TypeScript avec ts-rs

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Préférence du propriétaire : partager les types du back vers le front (utoipa -> openapi-typescript, ou
ts-rs / specta). Ici il n'y a pas d'API HTTP mais des commandes Tauri.

Faits vérifiés sur crates.io le 2026-11-30 :
- `tauri-specta` : dernière version stable 1.0.2 (2023), incompatible avec Tauri 2 ; la v2 est encore en
  version candidate (2.0.0-rc.x) d'après sa page lib.rs.
- `ts-rs` 12.0.1 (stable, MIT), 25 millions de téléchargements.

## Décision
- `ts-rs` génère les types TypeScript des structures et énumérations échangées (compatibles serde).
- Les fichiers générés vont dans `apps/tresse-desktop/ui/src/lib/types/generated/`, sont commités, et la
  CI échoue s'ils ne correspondent plus au code Rust (`git diff --exit-code` après génération).
- Un petit client écrit à la main (`ui/src/lib/api.ts`) appelle `invoke` avec ces types, une fonction par
  commande ; aucun `invoke` ailleurs dans le front.

## Alternatives écartées
- `tauri-specta` v2 : génère aussi les commandes, mais version candidate (risque de changements).
- Types écrits deux fois : dérive garantie à terme.

## Conséquences
- Les noms de commandes restent écrits à la main dans `api.ts` (une ligne par commande), relus en PR.

## Vérification
Job CI "types à jour" ; `tsc --noEmit` et `svelte-check` sans erreur.
