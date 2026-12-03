# ADR-0002 : Interface en Tauri 2 + SvelteKit (SPA) + TypeScript + Tailwind 4

- Statut : acceptée le 2026-11-30 : le propriétaire a demandé de construire l'interface proposée
  (`apps/tresse-desktop`) ; le responsable du frontend (l'auteur d'IDM-REA) peut la reprendre ou la
  remplacer en respectant le contrat (ADR-0013)
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
L'interface WPF ne tourne que sous Windows. Il faut une interface Windows et Linux, accessible, rapide à
faire évoluer, et qui respecte les préférences du propriétaire : front en TypeScript (SvelteKit ou React),
Tailwind, jamais de JavaScript non typé, pas de Leptos ni de Dioxus.

Faits vérifiés le 2026-11-30 :
- `tauri` 2.13.0 (publiée le 2026-11-28, Apache-2.0 OU MIT), 49 millions de téléchargements.
- La documentation officielle recommande pour SvelteKit `@sveltejs/adapter-static` avec
  `fallback: 'index.html'` et `ssr = false`, en mode SPA sans prérendu
  (https://v2.tauri.app/start/frontend/sveltekit/).
- Tauri applique la CSP seulement si elle est définie, et le pont vers Rust passe par des
  capacités (capabilities) qui accordent des permissions par fenêtre (https://v2.tauri.app/security/).

## Décision
- Tauri 2 (dernière 2.x publiée depuis plus de 72 h au démarrage du projet), WebView du système :
  WebView2 sous Windows, WebKitGTK 4.1 sous Linux.
- SvelteKit + Svelte 5, `adapter-static`, SPA, TypeScript `strict`, Tailwind 4 avec rayons à zéro
  (angles nets, préférence du propriétaire) et jetons de couleur issus de l'identité.
- Polices embarquées dans l'application (Inter, JetBrains Mono, Monoton pour le nom, licence OFL) : aucune ressource distante.
- Une capacité par fenêtre, permissions minimales, aucune URL distante dans les capacités, CSP stricte,
  `freezePrototype` activé, commandes restreintes par fenêtre (`AppManifest::commands` dans `build.rs`).
- Progression transmise par `tauri::ipc::Channel` (conçu pour des flux ordonnés et rapides), à 10 Hz
  au plus ; les événements Tauri restent réservés aux changements d'état ponctuels.

## Alternatives écartées
- egui / eframe : rendu immédiat très rapide, mais texte, accessibilité et finition d'une application de
  bureau en retrait ; pas de TypeScript.
- iced, Slint : interfaces natives Rust prometteuses, mais écosystème de composants plus réduit et pas de
  TypeScript (préférence du propriétaire).
- GTK 4 (gtk-rs) : excellent sous Linux, intégration Windows moins soignée.
- Qt via cxx-qt : chaîne C++ en plus, licence à étudier.
- Leptos, Dioxus : exclus par préférence du propriétaire.
- Electron : 100 Mo de plus par installation, Node côté application.

## Conséquences
- Deux langages (Rust et TypeScript) et deux écosystèmes de dépendances à surveiller (cargo et npm).
- Comportements différents entre WebView2 et WebKitGTK : tests sur les deux obligatoires.
- Mémoire : la WebView coûte de l'ordre de 80 à 150 Mo ; budget à mesurer (méthodologie, section 8).

## Si une autre technologie est choisie
Les contraintes restent : Windows et Linux, aucune entrée-sortie dans l'interface, contrat de
l'ADR-0013, aucune donnée du backend interprétée comme du HTML, aucun contenu distant.

## Vérification
Tests e2e WebDriver (tauri-driver) sous Windows et Linux ; aucune violation CSP dans la console pendant
les e2e ; mesure mémoire au repos et en charge à chaque version.

## Mise en oeuvre (2026-11-30)
- SvelteKit 3 : configuration passée au plugin Vite (`svelte.config.js` n'est plus lu), `tsconfig.json`
  qui étend `$app/tsconfig`, alias `#lib` par les imports de sous-chemin de `package.json` à la place de
  `$lib` ; les imports `#lib` portent leur extension (`.ts`, `.svelte.ts`), car TypeScript n'en ajoute
  pas derrière un import de sous-chemin. `$app/stores` n'existe plus : `$app/state` et `PageProps`.
- Icônes dessinées à la main en formes de base (`Icon.svelte`) au lieu de Lucide : un seul jeu, aucune
  dépendance, angles nets.
- CSP : aucun fichier inliné en `data:` (`build.assetsInlineLimit = 0`) ; Tauri ajoute lui-même
  l'empreinte du script de démarrage de SvelteKit.
- Prévisualisation sans Tauri : transport imité (`src/lib/api/preview.ts`), chargé seulement en
  développement (`import.meta.env.DEV`) et absent du build.
