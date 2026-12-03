# Bible de style de Tresse

Référence pour l'interface, l'extension, les icônes et les visuels. Justifications :
`02-identite.md`. L'interface relève du responsable du frontend (ADR-0013) : ce document est une
proposition, qu'il adapte.

## 1. Palette

Source : Color Hunt, https://colorhunt.co/palette/090040471396b13bffffcc00

Répartition 60-30-10 : fond (60 %), surfaces et violet profond (30 %), jaune signal et violet électrique
pour le point focal (10 %). Un seul jaune par écran à la fois quand c'est possible (le bouton principal
OU la progression mise en avant).

## 2. Jetons de couleur

Noms identiques dans les deux thèmes ; le thème suit le système, avec un choix manuel dans les réglages.
Contrastes mesurés (WCAG 2.x) le 2026-11-30 ; texte courant >= 4.5:1, éléments graphiques et bordures
de contrôles >= 3:1.

| Jeton | Sombre | Clair | Usage | Contraste vérifié |
|---|---|---|---|---|
| `--couleur-fond` | #090040 | #F4F1FF | Fond de fenêtre | - |
| `--couleur-surface` | #14094F | #FFFFFF | Panneaux, liste, dialogues | - |
| `--couleur-surface-haute` | #1E1260 | #E9E4F7 | Survol, ligne sélectionnée | - |
| `--couleur-separateur` | #2A1C75 | #DCD5F0 | Filets décoratifs (sans rôle d'identification) | - |
| `--couleur-bordure-controle` | #7A6FB5 | #8A80B8 | Bordure des champs et cases | 4.04 sur surface / 3.58 sur surface |
| `--couleur-texte` | #F4F1FF | #090040 | Texte principal | 15.97 / 19.34 sur surface |
| `--couleur-texte-doux` | #C9C2E6 | #352D6B | Texte secondaire | 10.44 / 12.08 sur surface |
| `--couleur-texte-discret` | #9D93C7 | #5C5390 | Libellés, aides, colonnes secondaires | 6.29 / 6.78 sur surface ; 5.67 / 5.46 sur surface haute |
| `--couleur-action` | #FFCC00 | #471396 | Fond du bouton principal | - |
| `--couleur-sur-action` | #090040 | #FFFFFF | Texte du bouton principal | 12.79 / 11.66 |
| `--couleur-action-2` | #471396 | #E9E4F7 | Fond des boutons secondaires | - |
| `--couleur-sur-action-2` | #F4F1FF | #090040 | Texte des boutons secondaires | 10.48 / 15.57 |
| `--couleur-accent` | #B13BFF | #8A1FD6 | Liens, sélection, éléments actifs | 4.18 / 6.47 sur surface |
| `--couleur-focus` | #FFCC00 | #8A1FD6 | Anneau de focus (2 px, décalé de 2 px) | 12.79 sur fond / 5.81 sur fond |
| `--couleur-piste` | #2A1C75 | #DCD5F0 | Fond de la barre de segments | - |
| `--couleur-brin-1` | #B13BFF | #B13BFF | Connexions 1, 4, 7... | 3.25 / 3.00 sur piste |
| `--couleur-brin-2` | #FFCC00 | #471396 | Connexions 2, 5, 8... | 9.13 / 8.23 sur piste |
| `--couleur-brin-3` | #F4F1FF | #090040 | Connexions 3, 6, 9... | 12.40 / 13.65 sur piste |
| `--couleur-succes` | #2BD67B | #1A7F4B | Terminé | 9.31 / 5.02 sur surface |
| `--couleur-erreur` | #FF5C7A | #C2183F | Échec | 5.98 / 6.01 sur surface |
| `--couleur-attention` | #FFCC00 | #7A5C00 | Nouvelle tentative planifiée, avertissement | 11.75 / 6.25 sur surface |

Règles :
- Jamais de jaune comme texte sur fond clair (1.36:1).
- Le violet électrique comme texte sur fond sombre : libellés courts et titres seulement (4.18 sur
  surface : sous le seuil AA pour du texte courant). Pour du texte courant, `--couleur-texte`.
- Un état n'est jamais codé par la couleur seule : pastille + libellé, ou icône + libellé.

## 3. Typographie

| Rôle | Police | Taille / hauteur de ligne | Graisse |
|---|---|---|---|
| Libellé | Inter | 12 / 16 px, lettres espacées de 0.02em en capitales | 500 |
| Tableau | Inter, chiffres tabulaires | 13 / 18 px | 400 (nom en 500) |
| Texte | Inter | 14 / 20 px | 400 |
| Titre de section | Inter | 16 / 22 px | 600 |
| Titre de fenêtre | Inter | 20 / 26 px | 600 |
| Nom "Tresse" (barre principale, À propos) | Monoton | 20 px et 34 / 40 px, lettres espacées de 0.04em | 400 |
| Technique (URL, empreinte, journal) | JetBrains Mono | 12 / 18 px | 400 |

Pile de repli : `Inter, "Segoe UI", system-ui, sans-serif` et `"JetBrains Mono", ui-monospace,
monospace`. Fichiers `woff2` embarqués (licence OFL, notée dans `docs/credits.md`).

## 4. Formes, espace, icônes

- Rayon : 0 partout (`border-radius: 0`). Tailwind 4 : réinitialiser l'espace de noms
  (`@theme { --radius-*: initial; }`) pour qu'aucune classe `rounded-*` n'existe (syntaxe à vérifier
  sur la version installée).
- Formes de base exactes et non étirées : triangle équilatéral, losange à 60 degrés, carré, cercle.
- Espacements : 4, 8, 12, 16, 24, 32 px. Hauteur d'une ligne de liste : 32 px (dense) ou 40 px (confort).
- Trait : 1 px pour les séparateurs, 2 px pour le focus et les icônes à 24 px.
- Icônes : dessinées pour Tresse (`Icon.svelte`), formes de base sur une grille de 24, trait de 2 px,
  angles nets, `currentColor`, tailles 16 et 22 px ; un seul jeu (Lucide n'est plus utilisé).
- Ombres : aucune ; la profondeur vient des surfaces (fond, surface, surface haute).
- Dégradés : aucun.

## 5. Composants clés

- Bouton principal : fond `--couleur-action`, texte `--couleur-sur-action`, 32 px de haut, padding 0 12 px,
  angles nets ; focus : contour 2 px `--couleur-focus` décalé de 2 px.
- Ligne de liste : 32 px, nom en 500, colonnes numériques alignées à droite en chiffres tabulaires.
- Pastille d'état : petit carré de 8 px de la couleur d'état + libellé (jamais la couleur seule).
- Barre de segments : hauteur 8 px (liste) ou 16 px (fenêtre de suivi), fond `--couleur-piste`, une
  portion par segment remplie de la couleur de sa connexion, 1 px de séparation entre segments.
- Logo : `identite/logo/` ; zone de protection a/2 ; jamais d'effet.

## 6. Mouvement

- 200 ms au plus, courbe `cubic-bezier(0.2, 0, 0, 1)`, seulement `transform` et `opacity`.
- `@media (prefers-reduced-motion: reduce)` : aucune animation, état final affiché directement.
- La progression se met à jour au plus 10 fois par seconde ; pas d'animation de la barre entre deux
  valeurs (on voit la vraie valeur).

## 7. Figures

- Anneaux borroméens (`identite/logo/figures/`) : écran À propos, liste vide.
- Diagramme de tresse (piste B) : décor de la fenêtre de suivi, une voie par connexion.
- Ces deux figures sont propres à Tresse : ne pas les réutiliser dans un autre projet.

## 8. Vérifications avant de livrer un visuel

Rendu regardé (pas seulement le code), test en niveaux de gris, en 16 et 32 px, en thème sombre et clair,
contrastes du tableau ci-dessus respectés, aucune forme étirée, aucun angle arrondi.
