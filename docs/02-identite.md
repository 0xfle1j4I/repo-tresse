# Identité : nom, logo, couleurs, typographie, interface

Nom (Tresse) et logo (piste C) validés par le propriétaire le 2026-11-30 ; recherche de marque et
noms de domaine reportés. Fichiers : `identite/logo/` (SVG et générateur), `visual-style.md` (bible
de style, jetons). L'interface étant confiée à l'auteur d'IDM-REA (ADR-0013), les sections 4 à 6 sont
une proposition qu'il adapte librement.

## 1. Le nom

### 1.1 Critères
1. Court (une ou deux syllabes), facile à dire en français et en anglais, et par une voix de synthèse
   (vidéos de démonstration).
2. Un sens lié au produit : plusieurs flux qui deviennent un seul fichier.
3. Libre là où il sera utilisé : crates.io, GitHub, aucun logiciel connu du même nom dans la catégorie.
4. Aucune référence à IDM ni à une marque existante.
5. Si possible, un lien avec la géométrie ou la physique (préférence du propriétaire).

### 1.2 Noms explorés

| Nom | Sens | Verdict |
|---|---|---|
| Tresse | Plusieurs brins entrelacés qui n'en font qu'un | Retenu (voir 1.3) |
| Afflux | Arrivée massive d'un fluide, de données | Finaliste ; sonorité proche de "flux", déjà très utilisé ; un SaaS et un outil d'imagerie légale homonymes sur GitHub |
| Faisceau | Faisceau de connexions ; fibré en mathématiques (fibration de Hopf) | Finaliste ; très juste, mais difficile à prononcer hors du français (voix de synthèse) |
| Torsade | Fils torsadés ensemble | Écarté : "torsade de pointes" est un trouble grave du rythme cardiaque ; projet réseau homonyme |
| Hopf | Fibration de Hopf (cercles entrelacés) | Écarté : pris sur crates.io, nom d'un mathématicien, peu parlant |
| Zellige | Mosaïque géométrique marocaine | Écarté : savoir-faire culturel à ne pas s'approprier, prononciation |
| Confluent | Rivières qui se rejoignent | Écarté : marque de Confluent Inc. (Kafka) |
| Estuaire | Embouchure | Écarté : trop proche d'Estuary (données) |
| Filament | Fil fin | Écarté : Google Filament, Laravel Filament |
| Tessel | Tesselle de mosaïque | Écarté : carte Tessel, proche de Tesseract (OCR) |
| Nuée | Essaim | Écarté : accent dans l'identifiant, sens flou |
| Ondée | Averse, multitude de gouttes | Écarté : accent, sens faible pour un outil |

### 1.3 Recommandation : Tresse

**Tresse** : "Plusieurs connexions, un seul fichier." (en anglais : "Many connections, one file.")

- Le produit : Tresse ouvre plusieurs connexions vers le même fichier, chacune apporte sa part, et les
  parts sont tressées en un fichier complet.
- Le lien mathématique et physique : la tresse est un objet étudié en mathématiques (groupe des tresses
  d'Artin, générateurs s1, s2...). Une tresse de cheveux à trois brins s'écrit (s1 s2^-1)^k ; en refermant
  (s1 s2^-1)^3, on obtient les anneaux borroméens, figure utilisée dans l'application (section 5). En
  physique quantique, tresser des quasi-particules (anyons) est la base du calcul quantique topologique.
- Prononciation : "tresse" en français, "tress" en anglais. Une syllabe, aucun piège pour une voix de
  synthèse.
- Écriture : "Tresse" dans une phrase, `tresse` dans les identifiants techniques (crates, binaires,
  dossiers), jamais "TRESSE".

Vérifications faites le 2026-11-30 :
- crates.io : `tresse`, `afflux`, `faisceau` libres (réponse 404 de l'API).
- GitHub : 196 dépôts contiennent "tresse" dans leur nom, aucun gestionnaire de téléchargements, aucun
  projet notable (au plus 24 étoiles, sans rapport : jeu de cartes, synthétiseur...).
- App Store : un synthétiseur iOS nommé "Tresse" (musique) ; catégorie différente.

Vérifications à faire par le propriétaire avant toute publication :
- marques : INPI (base marques) et EUIPO (TMview), classes 9 et 42 (logiciels) ;
- noms de domaine (par exemple `tresse.app`, `tresse.dev`, `gettresse.com`) et comptes (GitHub,
  réseaux) ;
- éventuellement un avis juridique si une marque proche existe en classe 9.

## 2. Le logo

### 2.1 Trois pistes (fichiers dans `identite/logo/pistes/`)

| Piste | Idée | Forces | Faiblesses |
|---|---|---|---|
| A, chevrons tressés | Trois chevrons de losanges (60 degrés) empilés, puis une pointe : une tresse en arête de poisson qui devient une flèche | Lecture immédiate "télécharger", tient à 16 px | Plus proche des icônes de téléchargement habituelles |
| B, trois brins | Diagramme exact de la tresse s1 s2^-1 s1, avec dessus/dessous, qui se termine en pointe | Le plus littéral, le plus "mathématique" | Illisible sous 32 px ; plus dense |
| C, triangle de morceaux (recommandée) | Triangle équilatéral pointé vers le bas, découpé en 9 triangles ; les 6 morceaux pointés vers le bas sont gardés, en tourniquet de 3 couleurs | Original, géométrique, se lit comme une flèche ET comme un fichier assemblé de morceaux venus de connexions différentes ; tient à 16 px | Moins littéral que B |

### 2.2 Construction de la piste C
- Grand triangle équilatéral de côté 3a, pointe en bas, découpé en triangles équilatéraux de côté a
  (3 rangées : 5, 3 et 1 triangles).
- Les 6 triangles pointés vers le bas sont gardés, chacun réduit uniformément à 84 % autour de son centre
  de gravité (les joints) ; les 3 triangles pointés vers le haut restent vides.
- Couleurs en tourniquet : chaque couleur occupe un coin et le morceau voisin dans le sens horaire. Le
  symbole a ainsi une symétrie de rotation d'un tiers de tour, comme la torsion d'une tresse, et sa
  silhouette reste une flèche vers le bas.
- Aucune forme étirée : triangles équilatéraux exacts, réduction uniforme seulement, angles nets.
- Pourquoi six morceaux et pas trois : un triangle de trois triangles rappellerait un symbole célèbre de
  jeu vidéo ; la version à six morceaux et pointe en bas s'en éloigne nettement. Ne jamais faire de
  variante à trois morceaux.

### 2.3 Fichiers livrés (`identite/logo/`)

| Fichier | Usage |
|---|---|
| `tresse-symbole-sombre.svg` | Symbole sur fond sombre (or, neige, bleu acier ; palette A depuis la refonte du 2026-12-14) |
| `tresse-symbole-clair.svg` | Symbole sur fond clair (graphite, bronze, ardoise) : l'or et la neige n'atteignent pas 3:1 sur fond clair |
| `tresse-symbole-mono.svg` | Une seule couleur (`currentColor`) : icône de la zone de notification, impressions |
| `tresse-icone-app.svg` | Icône d'application : tuile graphite #222831 aux coins arrondis (rayon 52 sur 256), symbole réduit uniformément ; `scripts/icones.sh` en tire les PNG, l'ICO et les images de l'installateur Windows |
| `tresse-horizontal-sombre.svg`, `tresse-horizontal-clair.svg` | Symbole + nom "tresse" ; le texte est un `<text>` en Bricolage Grotesque 800 à vectoriser (Inkscape : Chemin > Objet en chemin) une fois la police installée |
| `figures/borromeens-sombre.svg`, `figures/borromeens-clair.svg` | Figure "À propos" et état vide (section 5) |
| `generer_logos.py` | Générateur (Python standard, aucune dépendance) : toutes les coordonnées sont calculées |

Régénérer : `python3 -I identite/logo/generer_logos.py identite/logo`.

### 2.4 Règles d'usage
- Zone de protection : au moins a/2 de vide autour du symbole (a = côté d'un petit triangle).
- Taille minimale : 16 px (icône de fenêtre) ; en dessous de 24 px dans la zone de notification Linux,
  préférer la version monochrome.
- Interdits : étirer, arrondir les angles, ajouter ombre, contour ou dégradé, changer l'ordre des
  couleurs, faire tourner le symbole (sauf animation), le poser sur un fond qui ne contraste pas.
- Animation (démarrage, attente) : les 6 morceaux apparaissent un par un dans l'ordre du tourniquet, en
  opacité seulement, 6 x 80 ms ; avec "réduire les animations", le symbole s'affiche entier tout de
  suite.

## 3. Couleurs

Palette Color Hunt (4 230 "j'aime" le 2026-11-30, catégories dark et night) :
https://colorhunt.co/palette/090040471396b13bffffcc00

| Couleur | Hex | Rôle |
|---|---|---|
| Encre nuit | #090040 | Fond sombre (60 %), texte sur fond clair |
| Violet profond | #471396 | Surfaces d'action, boutons principaux, deuxième brin en thème clair (30 %) |
| Violet électrique | #B13BFF | Accent, sélection, premier brin |
| Jaune signal | #FFCC00 | Progression, action principale, point focal (10 %) |

Pourquoi : une nuit indigo calme pour des heures d'usage, un violet "numérique" pour l'énergie, et un seul
jaune pour ce qui compte (la progression, le bouton principal). Les trois couleurs de brins servent aussi à
distinguer les connexions dans la barre de segments.

Neutres et couleurs d'état (dérivés, hors palette) : voir `identite/visual-style.md` pour la liste complète
des jetons et les contrastes mesurés. Exemples mesurés (WCAG) :
- texte #F4F1FF sur #090040 : 17,38:1 ; texte #090040 sur #F4F1FF : 17,38:1 ;
- jaune #FFCC00 sur #090040 : 12,79:1 ; violet #B13BFF sur #090040 : 4,55:1 (texte normal : juste au
  seuil AA, réservé aux libellés courts et aux titres) ;
- en thème clair, le violet de texte devient #8A1FD6 (5,81:1) ; le jaune n'est jamais du texte sur fond
  clair (1,36:1), seulement un fond avec du texte encre (12,79:1).

## 4. Typographie

- **Inter** (OFL) pour toute l'interface : police la plus répandue dans les outils et tableaux de bord,
  très lisible en petite taille, chiffres tabulaires (`font-variant-numeric: tabular-nums`) pour que
  vitesses, tailles et durées ne "dansent" pas.
- **JetBrains Mono** (OFL) pour les adresses, empreintes, journaux et noms de fichiers techniques.
- **Monoton** (OFL) pour le seul nom "Tresse" : lettres tracées en brins parallèles (une tresse, des
  connexions multiples), choisie le 2026-12-03 après une recherche sur Pinterest (polices "multiline").
  Jamais sous 16 px ni pour un texte courant.
- Polices embarquées dans l'application (aucune requête vers Google Fonts, CSP stricte).
- Échelle : 12 px (libellés), 13 px (tableau dense), 14 px (texte), 16 px (titres de section), 20 px
  (titres de fenêtre), 28 px (À propos). Graisses : 400, 500, 600, 800 (nom de l'application).

## 5. Formes et figure

- Angles nets partout (rayon 0), formes de base non déformées : triangles équilatéraux, losanges à 60
  degrés, carrés, cercles.
- Grille de 4 px pour l'interface (espacements 4, 8, 12, 16, 24, 32), icônes 16 et 24 px.
- Icônes : jeu dessiné pour Tresse (formes de base, trait de 2 px à 24 px), voir `docs/visual-style.md`.
- Figure de l'application : les **anneaux borroméens**, fermeture de la tresse (s1 s2^-1)^3. Trois
  cercles égaux, chacun passe au-dessus d'un autre et sous le troisième (relation cyclique) : deux anneaux
  pris seuls ne sont pas liés, les trois ensemble le sont. Image du produit : aucun segment ne fait le
  fichier seul, tous ensemble le forment. Usages : écran "À propos", liste vide ("Aucun téléchargement
  pour le moment"), page de démarrage. À inscrire dans la liste des figures déjà utilisées (CLAUDE.md du
  projet) pour ne pas la reprendre ailleurs.
- Motif secondaire : le diagramme de tresse (piste B) comme décor discret de la fenêtre de suivi, une
  voie par connexion.

## 6. Interface

### 6.1 Principes
- Dense mais calme : on doit voir 20 téléchargements d'un coup d'oeil sans fatigue.
- Le résumé avant le détail : vitesse totale et nombre d'actifs toujours visibles.
- Un état = une forme ET une couleur (jamais la couleur seule) : pastille + libellé ("En pause",
  "Nouvelle tentative dans 20 s").
- Clavier d'abord : tous les raccourcis d'IDM-REA (Ctrl+N, Ctrl+F, Suppr, Entrée, double-clic).
- Animations courtes (200 ms au plus), `transform` et `opacity` seulement, désactivées par
  "réduire les animations".

### 6.2 Fenêtre principale

```
+---------------------------------------------------------------------------------------+
| [symbole] Tresse   [+ Ajouter] [Reprendre] [Pause] [Retirer]   [Dossier] [Réglages]   |
+------------------+--------------------------------------------------------------------+
| ETAT             | Rechercher (Ctrl+F)                                    23 éléments  |
|  Tous        23  +--------------------------------------------------------------------+
|  En cours     3  | Nom                     Taille    Progression        Vitesse  Reste |
|  Terminés    18  | debian-13.2-amd64.iso   3,9 Go    [####|##|###|..]   48 Mo/s  0:42  |
|  Inachevés    2  | Conférence S02E06 VF    812 Mo    [##########....]   vidéo    1:10  |
| CATEGORIES       | rapport-annuel.pdf      2,1 Mo    Terminé            -        -     |
|  Vidéos       7  | ...                                                                |
|  Musique      4  |                                                                    |
|  Documents    6  |                                                                    |
|  Archives     3  |                                                                    |
|  Programmes   2  |                                                                    |
|  Images       1  |                                                                    |
+------------------+--------------------------------------------------------------------+
| 3 actifs  -  52,4 Mo/s  -  limite : aucune                         Navigateur : relié |
+---------------------------------------------------------------------------------------+
```

### 6.3 Composant signature : la barre de segments
- Une barre horizontale à angles nets, découpée selon les segments réels du fichier.
- La part reçue de chaque segment est remplie de la couleur de sa connexion (violet, jaune, clair, en
  boucle) ; le reste est la couleur de fond de piste.
- Le découpage dynamique (une connexion libre prend la moitié d'un segment lent) se voit en direct.
- Lecteurs d'écran : `role="progressbar"`, `aria-valuenow` en pourcentage, et un libellé texte
  ("62 %, 8 connexions").

### 6.4 Autres fenêtres (parité IDM-REA, sans torrents)
Ajouter (Ctrl+N) ; Téléchargement détecté (capture : Télécharger, Plus tard, Annuler) ; Vidéo (qualités,
tailles estimées, audio seul, sous-titres, playlist) ; Liens (liste filtrable) ; Suivi (barre de
segments, connexions, vitesse, reprise possible, Pause / Reprendre / Ouvrir le dossier / Masquer) ;
Terminé ; Échec (nature, message du serveur, tentatives, ce qui est conservé, conseil, Réessayer) ;
Réglages (Général, Connexions, Reprises et fenêtres, Vidéos, Navigateur, Avancé) ; À propos.

### 6.5 Ton des textes
- Vouvoiement, phrases courtes, verbes d'action sur les boutons ("Télécharger", "Mettre en pause").
- Une erreur dit ce qui s'est passé et quoi faire : "Le serveur renvoie une page web au lieu du fichier :
  le lien a sans doute expiré. Relancez le téléchargement depuis le site."
- Les textes d'IDM-REA, déjà soignés, sont repris (ils font partie de la parité).

## 7. Suite

1. [x] Nom et piste de logo validés (2026-11-30).
2. [ ] Recherche de marque et de noms de domaine (section 1.3) : plus tard.
3. [ ] Design System (jetons, composants, logos) : à voir avec le responsable du frontend.
4. Vectorisation du nom (Inter 800) et génération des icônes (ICO Windows 16 à 256 px, PNG Linux 16 à
   512 px) en phase 9.
