# ADR-0013 : Backend et frontend séparés, reliés par un contrat versionné

- Statut : acceptée (répartition décidée par le propriétaire le 2026-11-30) ; technologie du frontend :
  au choix du responsable du frontend. Le 2026-11-30, le propriétaire a aussi demandé de construire
  l'interface proposée (ADR-0002), qui tourne sur le mode simulation : elle sert de base de départ.
- Date : 2026-11-30
- Décideurs : propriétaire du projet (backend) et auteur d'IDM-REA (frontend)

## Contexte
Deux personnes travaillent en parallèle : le propriétaire du dépôt (avec Claude Code) écrit le backend
Rust ; son ami, auteur d'IDM-REA, écrit le frontend. Sans frontière nette, chacun attendrait l'autre et
les changements de l'un casseraient le travail de l'autre.

## Décision
1. **Backend** : tout ce qui touche au réseau, aux fichiers, aux processus, au navigateur et à l'état :
   crates `tresse-core`, `tresse-engine`, `tresse-store`, `tresse-media`, `tresse-ipc`, `tresse-sys`,
   `tresse-service`, applications `tresse-host` et `tresse-cli`, et l'extension de navigateur (liée au
   protocole natif ; répartition à confirmer avec le responsable du frontend).
2. **Frontend** : l'interface (fenêtres, liste, réglages, accessibilité, thèmes), sans aucune
   entrée-sortie directe : il demande, le backend fait.
3. **Contrat** : la crate `tresse-api` définit les types échangés (JSON camelCase) ; ils sont exportés en
   TypeScript ; `docs/06-contrat-backend-frontend.md` décrit les opérations, événements, erreurs et
   exemples. Le contrat porte un numéro de version (`apiVersion`).
4. **Transport** : indépendant du contrat. Recommandé : Tauri 2 (commandes + `Channel`), dans le même
   processus (ADR-0002, proposée au responsable du frontend). Si le frontend choisit une autre
   technologie ou un autre processus, le même JSON passe par le canal local authentifié (ADR-0006).
5. **Travail en parallèle** : le backend fournit tôt un mode simulation qui respecte le contrat
   (téléchargements factices scriptés), pour que le frontend avance sans réseau ni moteur réel.
6. **Changements** : ajout compatible (nouveau champ facultatif, nouvelle opération) = même version ;
   changement incompatible = version + 1, dans une PR relue par les deux côtés, types régénérés dans la
   même PR.

## Alternatives écartées
- Frontend qui appelle directement les crates Rust internes : couplage fort, chaque refactorisation du
  backend casse l'interface.
- Démon séparé obligatoire (backend dans un autre processus) : plus robuste (les téléchargements
  continuent sans fenêtre) mais plus complexe (cycle de vie, démarrage, sécurité du canal) ; possible
  plus tard sans changer le contrat, grâce au point 4.

## Conséquences
- Le backend est testable entièrement sans interface (CLI, tests d'intégration).
- Le frontend peut être réécrit ou changé de technologie sans toucher au backend.
- Un fichier de types générés à garder synchronisé (contrôle en CI).

## Vérification
CI : types TypeScript régénérés identiques aux fichiers commités ; tests de sérialisation des exemples
JSON du contrat (`docs/06-contrat-backend-frontend.md`) ; le mode simulation rejoue chaque événement
du contrat au moins une fois.
