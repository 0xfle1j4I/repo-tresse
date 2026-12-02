# ADR-0014 : Exceptions de licence et d'avis tirées par Tauri

- Statut : acceptée (le propriétaire a délégué la décision le 2026-11-30 : "fais ce qu'il faut")
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
L'application de bureau (Tauri 2.12, ADR-0002) fait échouer `cargo deny check` pour deux raisons, sans
qu'aucune crate de Tresse soit en cause. Faits vérifiés le 2026-11-30 (`cargo deny` 0.20.2, `cargo tree`) :
- Licences : 5 crates sous MPL-2.0, toutes tirées par Tauri : `cssparser` 0.37 et 0.38,
  `cssparser-macros` 0.7, `dtoa-short` 0.3 et `selectors` 0.38 et 0.41 (analyse HTML/CSS de `tauri-utils`
  et `wry` via `dom_query`), `option-ext` 0.2 (via `dirs`, utilisé par Tauri).
- Avis RustSec de type "non maintenu", sans faille connue ni version corrigée compatible :
  - RUSTSEC-2024-0370 `proc-macro-error` : macro de compilation, tirée par `gtk`/`glib` 0.18 (liaisons
    GTK 3 de Tauri sous Linux) ;
  - RUSTSEC-2026-0370 `zvariant`, RUSTSEC-2026-0371 `zbus_names`, RUSTSEC-2026-0372 `zvariant_derive` :
    ces crates ont été fusionnées dans `zbus` 6.0 (https://github.com/z-galaxy/zbus/issues/2043) ;
    `tauri-plugin-opener` 2.7.3 exige `zbus` ^5.9 (afficher un fichier dans son dossier sous Linux).
- La MPL-2.0 est un copyleft faible, fichier par fichier : utiliser ces crates sans les modifier est
  permis dans un logiciel non libre ; en cas de distribution d'un exécutable, il faut indiquer où obtenir
  le code source des fichiers sous MPL (section 3.2 de la licence).

## Décision
Garder Tauri et `tauri-plugin-opener`, et lever ces blocages par des exceptions nommées, jamais en bloc :
- `deny.toml` : MPL-2.0 autorisée seulement pour les 5 crates ci-dessus (`[licenses] exceptions`) ; une
  nouvelle crate sous MPL-2.0 refera échouer le contrôle et demandera une décision.
- `deny.toml` : les 4 avis sont ignorés par identifiant, chacun avec sa raison ; tout autre avis (faille,
  crate retirée, nouvel abandon) fait toujours échouer la CI.
- Les paquets embarquent `docs/licences-tierces.md`, qui indique où obtenir le code source des crates
  sous MPL-2.0.

## Alternatives écartées
- Autoriser MPL-2.0 pour toutes les crates : une nouvelle dépendance copyleft passerait sans relecture.
- Régler `unmaintained = "workspace"` : masquerait tout abandon futur dans les dépendances indirectes.
- Remplacer `tauri-plugin-opener` par `xdg-open` / `explorer.exe` lancés à la main : du code de lancement
  de processus à maintenir et à sécuriser nous-mêmes (chemins, guillemets sous Windows), pour un gain
  limité tant que les crates zbus 5 n'ont pas de faille.
- Passer aux versions 3.0 alpha de Tauri : instables, et la règle des 72 h ne suffit pas pour une alpha.

## Conséquences
- `cargo deny check` repasse au vert ; la CI reste bloquante sur toute nouveauté.
- Dette suivie : les exceptions disparaissent quand Tauri quittera GTK 3 et quand `tauri-plugin-opener`
  passera à `zbus` 6.
- Avant toute distribution publique (phase 9), compléter `docs/licences-tierces.md` par la liste
  complète des notices (MIT, Apache-2.0, OFL des polices), générée par un outil (`cargo about` ou
  équivalent, à décider).

## Vérification
`cargo deny check` vert en CI. Revoir ces exceptions à chaque mise à jour de Tauri ou du greffon, et au
plus tard le 2027-03-01 ; retirer chaque ligne dès que `cargo tree -i <crate>` ne la trouve plus.

## Complément (2026-12-01, audit de la phase 8)
`cargo audit` signale aussi deux avis que `cargo deny` ne compte pas (avis "unsound" d'une dépendance
indirecte ; crate absente du graphe compilé). Aucune exception n'est ajoutée à `deny.toml` :
- RUSTSEC-2024-0429 `glib` 0.18 (`VariantStrIter` non sûr) : liaisons GTK 3 de Tauri ; Tresse
  n'utilise pas les variantes GLib. Disparaît avec le passage de Tauri à GTK 4.
- RUSTSEC-2026-0543 `chrono` (non maintenu) : dépendance facultative de `serde_with` (via
  `tauri-utils`), inscrite dans `Cargo.lock` mais jamais compilée (`cargo tree -i chrono --target all
  --all-features` : absente).
Rapport : `docs/audit-2026-12-01.md`.
