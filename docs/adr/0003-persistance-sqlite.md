# ADR-0003 : État persistant dans SQLite (rusqlite), WAL et synchronous=FULL

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
IDM-REA réécrit tout `downloads.json` toutes les 5 secondes pendant un téléchargement (fichier temporaire
puis remplacement). C'est sûr contre un fichier à moitié écrit, mais :
- le coût est proportionnel à la taille de l'historique (des milliers d'entrées terminées à terme) ;
- aucune transaction ne lie la progression des segments aux données réellement écrites sur le disque ;
- rechercher ou filtrer l'historique oblige à tout charger.

Faits vérifiés (https://www.sqlite.org/wal.html) : en WAL, `synchronous=NORMAL` reste cohérent mais peut
perdre les dernières transactions validées en cas de coupure de courant ; `synchronous=FULL` les garde.
Un plantage de l'application ne perd rien, quel que soit le réglage.

## Décision
- SQLite via `rusqlite` (0.43.x, MIT) avec la fonctionnalité `bundled` (même version de SQLite partout).
- `journal_mode=WAL`, `synchronous=FULL`, `foreign_keys=ON`, `busy_timeout=5000`.
- Une seule connexion, possédée par un fil dédié (acteur `Store`), qui reçoit des commandes par canal
  borné et regroupe les écritures de progression (au plus une transaction par seconde et par
  téléchargement actif).
- Migrations numérotées appliquées au démarrage (`PRAGMA user_version`), chacune testée sur une base
  de la version précédente.
- `PRAGMA quick_check` au démarrage ; une base abîmée est renommée (jamais supprimée) et signalée.
- Import unique des fichiers d'IDM-REA (`downloads.json`, `settings.json`), sans les cookies.

## Alternatives écartées
- JSON atomique (comme aujourd'hui) : coût O(n) à chaque sauvegarde, pas de transaction.
- `redb` (Rust pur, transactionnel) : solide, mais moins d'outils pour inspecter et réparer une base chez
  un utilisateur.
- `sqlx` + SQLite : asynchrone et vérifié à la compilation, mais lourd pour une base embarquée à
  connexion unique ; le modèle acteur + `rusqlite` est plus simple et prévisible.

## Conséquences
- Code C (SQLite) compilé dans l'application : surface supplémentaire, mais SQLite est l'une des bases les
  plus testées au monde.
- `synchronous=FULL` coûte un fsync par transaction : négligeable au rythme d'une transaction par
  seconde.

## Vérification
Test de coupure simulée (stockage qui perd les écritures non synchronisées) ; test de migration de
chaque version ; mesure du temps de démarrage avec 10 000 entrées d'historique (objectif < 200 ms).
