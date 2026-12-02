# ADR-0006 : Canal local limité à l'utilisateur, avec preuve d'identité du serveur

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Chaîne actuelle : extension -> messagerie native -> `BrowserHost.exe` -> canal nommé -> application.
Les messages contiennent des cookies de session. En C#, `PipeOptions.CurrentUserOnly` garantit, côté
serveur, que seul l'utilisateur courant se connecte, et côté client, que le serveur appartient au même
utilisateur. Les noms de tubes Windows sont globaux à la machine : sans cette vérification, un autre
utilisateur pourrait créer le tube le premier et recevoir les cookies.

Tokio fournit les sockets Unix et les tubes nommés Windows (`first_pipe_instance`,
`reject_remote_clients`), mais pas d'équivalent direct de `CurrentUserOnly` sans code `unsafe`.

## Décision
- Linux : socket Unix dans `$XDG_RUNTIME_DIR/tresse/` (dossier 0700, socket 0600) ; le serveur vérifie
  l'uid du pair (`peer_cred`). Sans `XDG_RUNTIME_DIR`, repli dans le dossier de données (0700).
- Windows : tube `\\.\pipe\tresse-<empreinte du SID utilisateur>`, créé avec `first_pipe_instance(true)`
  (échec si quelqu'un l'a créé avant) et `reject_remote_clients(true)`.
- Sur les deux systèmes, poignée de main mutuelle avant tout message : secret de 32 octets aléatoires
  stocké dans le dossier de données de l'utilisateur (droits de l'utilisateur seul), défi-réponse
  HMAC-SHA256 dans les deux sens, comparaison en temps constant. Un serveur qui ne connaît pas le secret
  ne reçoit rien.
- Trames : longueur sur 4 octets (petit-boutiste) + JSON UTF-8 ; requête <= 1 Mio (8 Mio pour une liste
  de liens, 5 000 liens au plus), réponse <= 1 Mio (limite imposée par Chrome).
- Le même canal sert à l'instance unique (une seconde instance transmet ses arguments puis s'arrête).

## Alternatives écartées
- Port TCP local (127.0.0.1) : joignable par tous les utilisateurs et par des pages web (rebond DNS).
- Crate `interprocess` (descripteurs de sécurité Windows) : protège le serveur, pas le client contre un
  tube créé par un autre ; la poignée de main reste nécessaire. Gardée en réserve.
- Vérifier le propriétaire du processus serveur (`GetNamedPipeServerProcessId`) : demande du code
  `unsafe` (API Win32) ; à réévaluer si `tresse-sys` reçoit une ADR `unsafe`.

## Conséquences
- Un secret de plus à protéger (fichier lisible par l'utilisateur seul) ; il ne protège que contre les
  autres comptes, pas contre un programme qui tourne déjà sous le même compte (hors modèle de menace).

## Mise en oeuvre (2026-12-01, phase 4)
- `crates/tresse-ipc` : trames, messages validés, secret local (`<données>/canal.secret`, 0600 sous
  Unix), poignée de main en calculs purs, client bloquant ; aucune dépendance à Tokio (l'hôte natif reste
  un programme à un fil). Le serveur asynchrone est dans `tresse-service::browser`.
- Dossier de données : celui de Tauri (`<XDG_DATA_HOME ou ~/.local/share>/app.tresse.desktop`,
  `%APPDATA%\app.tresse.desktop`), calculé aussi par l'hôte ; `TRESSE_DATA_DIR` le remplace (tests,
  installation portable), le canal s'y trouve alors aussi.
- Écart : le nom du tube Windows est `tresse-<empreinte du chemin du dossier de données>` et non du SID
  (le SID demande l'API Win32, donc du code `unsafe`) ; même effet (un nom par compte), et la poignée de
  main HMAC reste la vraie protection. Serveur Windows non vérifié sur ce poste (pas de chaîne MSVC) :
  à valider par la CI Windows et la recette Windows.
- Linux : le serveur refuse un dossier de socket qui n'est pas à l'utilisateur ou ouvert aux autres, et
  tout pair dont l'uid diffère ; une socket existante qui répond signale une instance déjà lancée
  (UI-08), une socket morte est remplacée.

## Vérification
Tests : serveur imposteur sans secret -> le client refuse et n'envoie rien ; message de 2 Mio -> refusé ;
trame tronquée -> refusée ; pair d'un autre uid (Linux, test d'intégration en CI) -> refusé.
