# Bible de style de Tresse

Référence pour l'interface, l'extension, les icônes et les visuels. Piste A "Graphite et or", choisie
par le propriétaire le 2026-12-14 parmi trois maquettes. L'interface relève du
responsable du frontend (ADR-0013) : ce document est une proposition, qu'il adapte.

## 1. Palette

Source : Color Hunt, https://colorhunt.co/palette/222831393e46ffd369eeeeee

Répartition 60-30-10 : graphite (fond et surfaces, 60 %), gris (filets, pistes, textes secondaires,
30 %), or pour le point focal (10 %) : le bouton principal, la progression mise en avant, la
sélection. Un seul or fort par zone quand c'est possible.

## 2. Jetons de couleur

Noms identiques dans les deux thèmes ; le thème suit le système, avec un choix manuel dans les
réglages. Contrastes mesurés (WCAG 2.x) le 2026-12-14 ; texte courant >= 4.5:1, éléments graphiques et
bordures de contrôles >= 3:1.

| Jeton | Sombre | Clair | Usage | Contraste vérifié (sombre / clair) |
|---|---|---|---|---|
| `--fond` | #1D2229 | #F4F4F5 | Fond de fenêtre | - |
| `--surface` | #222831 | #FFFFFF | Panneaux, cartes, pied des fenêtres | - |
| `--surface-haute` | #2A3039 | #E2E4E8 | Survol, ligne choisie, carte en relief | - |
| `--champ` | #1B2027 | #FFFFFF | Fond des champs | - |
| `--separateur` | #393E46 | #DADDE1 | Filets décoratifs | - |
| `--bordure-controle` | #737A84 | #80868F | Bordure des champs et cases | 3.69 sur fond, 3.42 sur surface / 3.34 sur fond, 3.67 sur surface |
| `--texte` | #EEEEEE | #222831 | Texte principal | 13.78 sur fond, 12.78 sur surface / 13.49, 14.83 |
| `--texte-doux` | #C3C8CF | #393E46 | Texte secondaire | 9.51, 8.82 / 9.79, 10.76 |
| `--texte-discret` | #9CA2AB | #5D636C | Libellés, aides, colonnes secondaires | 6.22, 5.77, 5.17 sur surface haute / 5.51, 6.06, 4.76 |
| `--action` | #FFD369 | #FFD369 | Fond du bouton principal | - |
| `--sur-action` | #222831 | #222831 | Texte du bouton principal | 10.43 |
| `--accent` | #FFD369 | #7A5A00 | Liens, sélection, éléments actifs | 10.43 sur surface / 5.81 sur fond, 6.38 sur surface |
| `--focus` | #FFD369 | #7A5A00 | Anneau de focus (2 px, décalé de 2 px) | 11.25 sur fond / 5.81 sur fond |
| `--piste` | #393E46 | #DADDE1 | Fond des barres de progression | - |
| `--brin-1` | #FFD369 | #222831 | Connexions 1, 4, 7... | 7.57 / 10.88 sur piste |
| `--brin-2` | #EEEEEE | #8A6500 | Connexions 2, 5, 8... | 9.28 / 3.91 sur piste |
| `--brin-3` | #8FA3B8 | #5B6E85 | Connexions 3, 6, 9... | 4.15 / 3.84 sur piste |
| `--succes` | #8BD49C | #1A7F4B | Terminé | 8.47 sur surface / 4.57 sur fond |
| `--erreur` | #FF8F8F | #C2183F | Échec | 6.76 sur surface / 5.46 sur fond |
| `--attention` | #FFD369 | #7A5C00 | Nouvelle tentative, avertissement | 10.43 / 5.69 sur fond |
| `--voile` | graphite 60 % | graphite 45 % | Fond derrière une boîte de dialogue | - |

Règles :
- Jamais d'or comme texte sur fond clair (1.3:1) : en clair, l'or ne sert que de fond de bouton.
- Un état n'est jamais codé par la couleur seule : point + libellé, ou icône + libellé.
- Vert de réussite en clair : pas en texte sur `--surface-haute` (3.95) ; le point suffit.

## 3. Typographie

| Rôle | Police | Taille / hauteur de ligne | Graisse |
|---|---|---|---|
| Libellé | Bricolage Grotesque | 11 / 16 px, capitales espacées de 0.08em | 500 |
| Tableau | Bricolage Grotesque | 13 / 18 px (nom en 600, détail en 12 px) | 400 |
| Texte | Bricolage Grotesque | 14 / 20 px | 400 |
| Titre de section | Bricolage Grotesque | 16 / 22 px | 600 |
| Titre de fenêtre | Bricolage Grotesque | 21 / 26 px, lettres resserrées de 0.02em | 700 |
| Grand chiffre (suivi) | Bricolage Grotesque | 60 / 56 px, resserré de 0.04em | 800 |
| Nom "tresse" (barre principale, À propos) | Bricolage Grotesque, en minuscules | 24 px et 40 px, resserré de 0.03em | 800 |
| Technique (URL, chemin, empreinte, journal) | JetBrains Mono | 12 / 18 px | 400 |

- Bricolage Grotesque (Mathieu Triay, OFL 1.1), variable : graisse 200 à 800 et taille optique ; la
  taille optique s'adapte seule (dessin plus ouvert en petit, plus serré en grand).
- Chiffres tabulaires (`font-variant-numeric: tabular-nums`) seulement là où des nombres s'alignent
  (tailles, vitesses, pourcentages, durées) : jamais sur les noms de fichiers.
- Pile de repli : `"Bricolage Grotesque Variable", "Segoe UI", system-ui, sans-serif` et
  `"JetBrains Mono", ui-monospace, monospace`. Fichiers `woff2` embarqués (licences dans
  `docs/credits.md`). La police de l'interface se change dans Réglages > Apparence (tâche 3).

## 4. Formes, espace, icônes

Tresse n'est plus "tout carré" (décision du propriétaire, 2026-12-14) : arrondis et formes variées,
toujours sans forme étirée.

- Rayons : `--rayon-case` 4 px (cases, touches), `--rayon-champ` 8 px (champs, éléments de menu),
  `--rayon-carte` 12 px (cartes, options), `--rayon-panneau` 14 px (panneaux, boîtes de dialogue),
  `--rayon-pastille` (boutons, étiquettes d'état, filtres, barres de progression).
- Boutons d'icône seuls : cercles de 36 px. Points d'état : cercles de 8 px. Bouton radio : anneau.
- Formes de base exactes et non étirées : cercle, triangle équilatéral, hexagone régulier, rectangle
  arrondi ; une échelle uniforme seulement.
- Espacements : 4, 8, 12, 16, 24, 32 px. Hauteurs : 32 (petit), 36 (bouton, champ), 44 (cible tactile).
- Lignes de la liste : 56 px (nom, puis site, taille et barre) ; 44 px en densité compacte, où
  boutons et champs passent de 36 à 32 px (`--hauteur-controle`).
- L'utilisateur peut changer la police du texte (Réglages > Apparence) ; le nom "tresse" garde
  Bricolage Grotesque (`--font-marque`).
- Trait : 1 px pour les filets, 2 px pour le focus et les icônes de 24 px.
- Icônes : dessinées pour Tresse (`Icon.svelte`), grille de 24, trait de 2 px, `currentColor`, tailles
  16 et 22 px ; un seul jeu.
- Ombres : aucune ; la profondeur vient des surfaces. Dégradés : aucun.

## 5. Composants clés

- Bouton (36 px, pastille, padding 0 16 px) : principal (or, texte graphite, 700), secondaire (contour
  `--texte-discret`, fond transparent), discret (sans contour). Désactivé : contour et texte atténués,
  jamais un bouton plein délavé.
- Champ : 36 px, `--champ`, bordure `--bordure-controle`, `--rayon-champ`.
- Case et radio : dessinées (mêmes formes sous WebKitGTK et WebView2), cochées en or (sombre) ou
  graphite (clair).
- Étiquette d'état : pastille `--surface-haute`, point rond de la couleur d'état, libellé, sur une
  seule ligne.
- Barre de progression : 4 px (liste) ou 8 px (suivi), fond `--piste`, bouts ronds ; une portion par
  segment, de la couleur de sa connexion, 2 px entre les segments.
- Pied des fenêtres : 68 px, `--surface`, boutons à droite, information à gauche.
- Logo : `identite/logo/` aux couleurs des brins ; zone de protection a/2 ; jamais d'effet.

## 6. Mouvement

- 200 ms au plus, courbe `cubic-bezier(0.2, 0, 0, 1)`, seulement `transform` et `opacity`.
- `@media (prefers-reduced-motion: reduce)` : aucune animation, état final affiché directement.
- La progression se met à jour au plus 10 fois par seconde, sans animation entre deux valeurs.

## 7. Figures

- Anneaux borroméens (`identite/logo/figures/`) : écran À propos, liste vide.
- Diagramme de tresse : fenêtre de suivi, une voie par connexion.
- Ces deux figures sont propres à Tresse : ne pas les réutiliser dans un autre projet.

## 8. Vérifications avant de livrer un visuel

Rendu regardé (pas seulement le code), test en niveaux de gris, en 16 et 32 px, en thème sombre et
clair, contrastes du tableau ci-dessus respectés, aucune forme étirée.
