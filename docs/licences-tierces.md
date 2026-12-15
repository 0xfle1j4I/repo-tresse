# Licences tierces de Tresse

Ce fichier accompagne les paquets de Tresse (installateur Windows, AppImage, `.deb`, `.rpm`).

## Composants sous Mozilla Public License 2.0

Tresse contient, sans modification, les composants suivants, distribués sous la Mozilla Public License
2.0 (texte : https://www.mozilla.org/MPL/2.0/). Leur code source est disponible aux adresses indiquées et
sur https://crates.io (une archive par version).

| Composant | Versions | Code source |
|---|---|---|
| cssparser | 0.37.0, 0.38.0 | https://github.com/servo/rust-cssparser |
| cssparser-macros | 0.7.1 | https://github.com/servo/rust-cssparser |
| dtoa-short | 0.3.5 | https://github.com/upsuper/dtoa-short |
| option-ext | 0.2.0 | https://github.com/soc/option-ext |
| selectors | 0.38.0, 0.41.0 | https://github.com/servo/stylo |

Ces composants sont tirés par Tauri (ADR-0014). La liste est à tenir à jour avec `deny.toml`.

## Licence Boost (BSL-1.0)

`clipboard-win` et `error-code` (presse-papiers sous Windows, ADR-0016) sont distribuées sous la
Boost Software License 1.0 (https://www.boost.org/LICENSE_1_0.txt), qui n'exige pas de notice pour un
exécutable ; elle est rappelée ici par transparence.

## Polices

Bricolage Grotesque et JetBrains Mono sont distribuées sous la SIL Open Font License 1.1
(https://openfontlicense.org) ; voir `docs/credits.md`.

## Autres composants

Les autres bibliothèques utilisées sont sous licences permissives (MIT, Apache-2.0, BSD, ISC, Zlib,
Unicode-3.0), contrôlées par `cargo deny`. La liste complète des notices sera générée avant toute
distribution publique (ADR-0014, phase 9).
