# ADR-0011 : Droits sur le code d'origine et licence de Tresse

- Statut : décidée (2026-11-30)
- Date : 2026-11-30
- Décideurs : propriétaire du projet et auteur d'IDM-REA

## Décision (2026-11-30)
Projet personnel. Le projet d'origine appartient à l'ami du propriétaire, qui co-développe Tresse
(frontend, ADR-0013) : la reprise du code et des textes d'IDM-REA se fait avec lui. Aucune
licence publique pour l'instant (tous droits réservés aux deux auteurs). Avant d'en ajouter une :
accord écrit des deux auteurs et choix de la licence (options ci-dessous).

## Diffusion (2026-12-02)
Décision du propriétaire : code publié sur https://github.com/0xfle1j4I/repo-tresse, visible de tous,
toujours sans licence de réutilisation (tous droits réservés aux deux auteurs).

## Contexte
Le dépôt IDM-REA ne contient aucun fichier LICENSE (vérifié le 2026-11-30). Sans licence, le code reste
la propriété exclusive de son auteur (commits signés "Elbarron07"). Une réécriture qui reprend la
conception, les comportements, les textes de l'interface et l'extension peut être considérée comme une
oeuvre dérivée.

Autres contraintes :
- SignPath Foundation (signature Windows gratuite pour l'open source) exige une licence approuvée par
  l'OSI (https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options).
- Les outils téléchargés à l'exécution gardent leur licence : yt-dlp (Unlicense), Deno (MIT), ffmpeg
  (versions GPL) ; ils ne sont pas redistribués dans l'installateur (ADR-0007).

## Options pour une diffusion future
1. Confirmer que le propriétaire est l'auteur d'IDM-REA, ou obtenir l'accord écrit de l'auteur.
2. Choisir la licence de Tresse :
   - `MIT OR Apache-2.0` : usage de l'écosystème Rust, compatible avec toutes les dépendances
     envisagées et avec SignPath ;
   - `GPL-3.0-or-later` : impose que les dérivés restent libres ;
   - propriétaire (fermée) : pas de SignPath, signature payante.
3. Recommandation : `MIT OR Apache-2.0`, sauf volonté de copyleft.

## Vérification
Fichiers `LICENSE-MIT` / `LICENSE-APACHE` (ou `LICENSE`) présents avant le premier commit public ;
`cargo deny check licenses` vert.
