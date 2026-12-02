# ADR-0005 : Concurrence par acteurs Tokio, annulation hiérarchique, écriture disque découplée

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
IDM-REA protège son état par des verrous (`lock`) répartis dans le service et dans chaque élément, et
interroge des minuteries toutes les secondes (reprises) et toutes les 5 secondes (sauvegarde). Cela
marche, mais il faut raisonner sur l'ordre des verrous et rien ne borne la mémoire en attente.

Références : "Actors with Tokio" (https://ryhl.io/blog/actors-with-tokio/) ; arrêt propre avec
`CancellationToken` et `TaskTracker` de tokio-util (https://tokio.rs/tokio/topics/shutdown).

## Décision
- Tokio multi-fil, celui de Tauri (`tauri::async_runtime`) dans l'application, le même dans la CLI.
- Un acteur par sous-système, propriétaire exclusif de son état, piloté par un canal `mpsc` BORNÉ et des
  réponses `oneshot` : `Queue` (liste et file d'attente), `Store` (SQLite, sur son propre fil),
  `Tools` (installation des outils, une seule à la fois), `Analyses` (cache des analyses vidéo),
  `IpcServer`.
- Chaque téléchargement actif = une tâche avec un `CancellationToken` enfant ; pause = annulation.
- Toutes les tâches sont créées via un `TaskTracker` ; l'arrêt suit un ordre fixe avec un délai global.
- Les connexions n'écrivent pas elles-mêmes sur le disque : elles envoient `(position, octets)` à un
  écrivain par téléchargement (canal borné = contre-pression naturelle). L'écrivain fait les écritures
  positionnelles sur un fil bloquant, puis `sync_data` avant toute validation de progression.
- Les reprises planifiées utilisent `sleep_until` (aucune boucle d'interrogation).

## Alternatives écartées
- Verrous partagés (`Arc<Mutex<...>>`) partout : portage direct, mais mêmes difficultés qu'en C#.
- Framework d'acteurs (actix, ractor) : dépendance lourde pour un besoin couvert par Tokio.
- io_uring / tokio-uring : Linux seulement, gain non démontré pour quelques connexions.

## Conséquences
- Mémoire en attente bornée par construction : connexions x capacité du canal x taille de bloc.
- Un acteur traite un message à la fois : les opérations longues (I/O) sont déléguées à des tâches.

## Vérification
Tests en temps simulé (`tokio::time::pause`) ; test d'arrêt pendant 8 connexions actives (tout se ferme
en moins de 5 s, progression cohérente) ; lint `await_holding_lock` en `deny`.
