# ADR-0010 : Extension en TypeScript strict, sans bundler, Chrome d'abord

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
L'extension d'IDM-REA (Manifest V3, ~1 100 lignes) est en JavaScript non typé, ce que les préférences du
propriétaire excluent. Ses règles sont déjà isolées dans `lib/rules.js` avec 19 tests Deno qui passent
(vérifié le 2026-11-30).

La documentation de Chrome rappelle que les scripts de contenu partagent le processus des pages web non
fiables : le service worker doit vérifier l'expéditeur et nettoyer les données avant de les transmettre à
l'hôte natif (https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging).

## Décision
- Portage en TypeScript `strict` (`noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`), compilé par
  `tsc` en modules ES ; aucun bundler (moins de dépendances npm).
- Types du protocole générés depuis `tresse-ipc` (ts-rs), comme pour l'interface.
- Service worker : n'accepte que `sender.id === chrome.runtime.id`, des onglets http(s), des messages
  dont le type est connu et dont les champs sont validés et bornés.
- Tests : `deno test` (TypeScript natif), les 19 tests portés + les nouveaux.
- Navigateurs v1 : Chrome, Edge, Brave, Chromium, Vivaldi. Firefox en v1.1 (manifeste d'hôte natif et
  clé `allowed_extensions` différents).
- Nouvelle clé de manifeste, donc nouvel identifiant d'extension, propre à Tresse.

## Conséquences
- Les utilisateurs d'IDM-REA rechargent une nouvelle extension (guide de migration, phase 9).
- Publication sur le Chrome Web Store et Edge Add-ons possible plus tard (évite le mode développeur).

## Mise en oeuvre (2026-12-01, phase 4)
- `extension/` : `src/` (TypeScript), `static/` (manifeste, pages, icônes), `tests/` (Deno),
  `scripts/build.ts` (exécuté par Node, sans bundler) ; résultat dans `extension/dist`.
- Deux projets `tsc` : modules (service worker, fenêtres ; imports en `.ts` réécrits en `.js` par
  `rewriteRelativeImportExtensions`) et script de page à part (script classique, sans `export`).
- Types du protocole générés par `cargo xtask types` dans `extension/src/generated` (fonctionnalité
  `typescript` de `tresse-ipc`, absente de l'hôte natif) ; liste des sites vidéo générée depuis
  `crates/tresse-service/data/sites-video.json` (test Deno de concordance).
- Identifiant : `aaimkiidhabefibammcagilkccnncpbb` (clé publique dans le manifeste ; la clé privée n'a
  pas été gardée : elle ne sert ni au chargement en mode développeur, ni au Chrome Web Store).
- Écarts au portage : DOM du bouton construit sans `innerHTML` ; liens magnet et `.torrent` laissés au
  navigateur (ADR-0009) ; couleurs et angles de l'identité de Tresse.
- Tests : `cargo xtask ci` lance `npm run check`, `npm run build` et `deno test` quand les dépendances
  de l'extension sont installées ; la CI GitHub ne les lance pas encore (action Deno à épingler).

## Vérification
`tsc --noEmit` sans erreur ; tests Deno verts ; test qui envoie un message d'un autre `sender.id` et
vérifie qu'il est refusé.

## Complément (2026-12-01)
Variante Firefox et LibreWolf avancée à la demande du propriétaire (tests sous LibreWolf 158) : même
code, manifeste adapté par `scripts/build.ts` (`background.scripts` en module, `options_ui`,
`browser_specific_settings.gecko.id = tresse@app.tresse`, sans `key`), contrôle des pages de
l'extension par `chrome.runtime.getURL("")` (`moz-extension://<uuid>/`), manifeste d'hôte au format
Firefox (`allowed_extensions`), écrit dans `~/.librewolf/native-messaging-hosts` et
`~/.mozilla/native-messaging-hosts` : `Services.dirsvc` de LibreWolf 158 donne ces deux dossiers (plus
`/usr/lib/librewolf` et `/usr/lib/mozilla`), jamais les dossiers XDG de ses profils ; sous Windows,
LibreWolf lit la clé de Mozilla. Pas encore signée par Mozilla (publication : après la décision de
licence, ADR-0011).
