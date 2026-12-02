# ADR-0016 : Presse-papiers sous Windows par clipboard-win (licence BSL-1.0)

- Statut : acceptée (le propriétaire a délégué les décisions de la fin du projet le 2026-12-01 :
  "continu jusqu'à la fin du projet en autonomie" ; à revoir s'il préfère une autre voie)
- Date : 2026-12-01
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
La surveillance du presse-papiers (UI-07, T7.3) marche sous Linux (`tresse_sys::clipboard`, X11 et
XFixes). Sous Windows, elle manquait : l'API Win32 (`GetClipboardSequenceNumber`, `OpenClipboard`,
`GetClipboardData`) demande de l'`unsafe`, interdit hors d'une ADR dédiée, et la crate prévue
d'abord, arboard, tire `clipboard-win` et `error-code`, sous Boost Software License 1.0, absente de
`deny.toml`. Faits vérifiés le 2026-12-01 sur crates.io : `clipboard-win` 5.4.3 (2026-10-23, 84
millions de téléchargements, dépôt DoumanAsh/clipboard-win), seule dépendance obligatoire
`error-code` 3.4.0 (2026-08-15, même auteur) ; aucune fonctionnalité par défaut ; API publique sûre
(`raw::seq_num`, `raw::size`, `Clipboard::new_attempts`, `get(formats::Unicode)`).

## Décision
Utiliser `clipboard-win` directement (Windows seulement, sans arboard ni `windows-win`) et autoriser
la BSL-1.0 par exceptions nommées pour ces deux crates dans `deny.toml`, jamais en bloc.
- La BSL-1.0 est permissive et approuvée par l'OSI ; elle n'impose aucune notice pour un exécutable
  (seulement pour une copie du code source).
- Fonctionnement : le numéro de séquence est relu toutes les 500 ms sans lire le contenu ; le texte
  n'est lu que lorsqu'il change et que la surveillance est activée, après vérification de sa taille
  (64 Kio au plus, comme sous Linux) ; jamais journalisé ni gardé (empreinte seulement, pour ne pas
  le proposer deux fois de suite).
- Aucun `unsafe` dans Tresse : il reste dans la crate.

## Alternatives écartées
- Code Win32 dans `tresse-sys` : `unsafe` à écrire, relire et maintenir nous-mêmes pour quatre appels.
- arboard : une couche de plus (et `windows-win` pour la surveillance), même licence.
- `AddClipboardFormatListener` (notifications sans relecture) : demande une fenêtre et une boucle de
  messages, donc de l'`unsafe` ou `windows-win` ; la relecture d'un numéro est négligeable.
- Lancer `powershell Get-Clipboard` : un processus toutes les 500 ms, et le contenu lu à chaque fois.

## Conséquences
- `cargo deny` refusera toute autre crate sous BSL-1.0 sans nouvelle décision.
- Pas de test automatique sous Windows ici (pas de session Windows) : la CI Windows compile et lance
  clippy ; la recette Windows doit vérifier qu'un lien copié affiche le bandeau.

## Vérification
`cargo clippy -p tresse-sys --target x86_64-pc-windows-msvc --all-targets -- -D warnings` vert ;
`cargo deny check` vert ; recette Windows 11 (copie d'un lien de fichier, puis d'une page vidéo).
