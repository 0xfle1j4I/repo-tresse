# Performance : budgets et journal des mesures

Budgets : `03-methodologie.md`, section 8.1 (PERF-01 à PERF-09). Bancs : section 8.2 (B-01 à B-06).

Méthode : mode release, machine au repos, 5 exécutions, médiane et dispersion. Chaque mesure indique
la date, la machine, le système, la version de Tresse et la commande exacte.

## Machine de mesure "portable Linux"

AMD Ryzen 5 PRO 7530U (6 coeurs, 12 fils), 13 Gio de mémoire, SSD NVMe ; système de fichiers btrfs
(`compress=zstd:3`) sur un volume chiffré LUKS ; Linux 7.2.15 (Arch) ; Rust 1.99.1, profil release.
Le faux serveur (`tresse-testkit`) tourne sur la même machine et sert le fichier depuis la mémoire :
il prend sa part du processeur pendant les mesures.

## Journal

### 2026-12-01, version 0.1.0 (après le commit 89fd920)

Commande : `cargo test -p tresse-cli --release --test bench -- --ignored --nocapture --test-threads 1`
(`apps/tresse-cli/tests/bench.rs`). Contenu pseudo-aléatoire (incompressible : la compression de
btrfs ne fausse pas le débit).

B-01 et B-02 (`tresse-cli get --json`, médiane [min - max] de 5 exécutions ; processeur = temps
utilisateur + système du processus ; écritures = appels système d'écriture, `/proc/self/io`) :

| Taille | Connexions | Débit (Mio/s) | Processeur (s) | Écritures / Gio | Mémoire max (Mio) |
|---|---|---|---|---|---|
| 100 Mio | 1 | 561 [501 - 584] | 0,20 | 5 335 | 37 |
| 100 Mio | 4 | 489 [455 - 524] | 0,34 | 4 669 | 47 (max 51) |
| 100 Mio | 8 | 481 [456 - 493] | 0,38 | 5 437 | 51 (max 55) |
| 100 Mio | 16 | 494 [475 - 499] | 0,40 | 7 076 | 53 (max 63) |
| 1 Gio | 1 | 639 [494 - 674] | 2,03 | 6 570 | 61 (max 68) |
| 1 Gio | 4 | 576 [510 - 583] | 2,56 | 3 395 | 64 (max 65) |
| 1 Gio | 8 | 503 [380 - 574] | 2,61 | 3 410 | 67 (max 71) |
| 1 Gio | 16 | 573 [545 - 591] | 2,66 | 3 759 | 74 (max 78) |

- Référence PERF-01 : `dd if=<même contenu> bs=4M conv=fdatasync`, 1 Gio : 677 Mio/s [653 - 680].
- B-03 : mémoire résidente relevée toutes les 100 ms pendant 1 Gio sur 8 connexions (29 relevés) :
  médiane 52 Mio, maximum 59 Mio ; elle ne grandit pas avec la taille du fichier.
- PERF-02 : 1 Gio limité à 100 Mo/s (`--limite 97656`) : 10,8 s, 1,74 s de processeur, soit 16,1 % d'un
  coeur (une exécution).
- PERF-03 : 3 fichiers de 1 Gio, 8 connexions chacun, par la file réelle (`tresse-cli lot`) : 498 Mio/s
  au total, mémoire max 186 Mio, 14,5 s de processeur (une exécution).
- B-05 : 1 000 fichiers de 100 Kio par la file (3 simultanés, `tresse-cli lot`) : 7,1 s, soit 7,1 ms par
  fichier ; 996 connexions TCP ouvertes (une exécution).
- B-04 (NTFS, première écriture lointaine) : à mesurer lors de la recette Windows.
- B-06 (latence et pertes simulées) : pas encore mesuré (serveur de test à étendre).
- Appels système de lecture : `/proc/self/io` ne compte pas les lectures sur les sockets ; un décompte
  complet demande `strace` ou `perf trace` (droits root ou outil à installer) : phase 8.
- 10 Gio (B-01) : non mesuré, le faux serveur garde le fichier en mémoire (13 Gio sur la machine).

### Écarts aux budgets (à accepter ou à corriger en phase 8)

| Budget | Mesure | Écart | Cause probable | Levier (section 8.3), à mesurer avant/après |
|---|---|---|---|---|
| PERF-01 : >= 90 % de `dd` | 1 connexion : 94 % ; 4, 8, 16 connexions : 74 à 85 % | oui, à plusieurs connexions | `sync_data` tous les 64 Mio (environ 8 par seconde, chacun coûteux sur btrfs chiffré) quand `dd` ne synchronise qu'à la fin ; faux serveur sur la même machine | synchronisation toutes les 2 s seulement, ou 256 Mio ; refaire la mesure sur ext4 et sous Windows |
| PERF-02 : <= 10 % d'un coeur à 100 Mo/s | 16,1 % ; 18,4 à 20,6 % le 2026-12-15 (machine chargée) | oui | temps système des écritures (chiffrement LUKS, sommes de contrôle btrfs) compté avec le processus ; réveils du limiteur | séparer temps utilisateur et système ; regrouper les écritures (>= 1 Mio contigu) ; mesurer sur ext4 |
| PERF-03 : <= 60 Mo pour 3 x 8 connexions | 186 Mio ; 58 à 59 Mio avec une file de 4 blocs (2026-12-15) | corrigé | file connexion -> écrivain de 64 blocs par téléchargement et tampons de lecture par connexion ; base mémoire du processus vers 35 Mio | réduire la file (8 blocs par connexion, comme prévu en 8.3) et mesurer le débit en même temps |
| B-05 : connexions réutilisées | 996 connexions pour 1 000 fichiers ; 1 après correction (2026-12-14) | corrigé | la réponse de la sonde (`Range: bytes=0-0`) n'est sans doute pas lue jusqu'au bout, la connexion n'est pas rendue au pool | lire le corps de la sonde (1 octet) avant de la relâcher |

### 2026-12-14, refonte (tâche 19)

B-05 (`cargo test -p tresse-cli --release --test bench -- --ignored --nocapture --test-threads 1 b_05`) :
avant, 7,5 s et 991 connexions TCP ; après lecture du corps de la sonde (`probe.rs`), 7,4 s et
1 connexion. Le faux serveur pose maintenant `TCP_NODELAY` (comme nginx) : sans lui, la réutilisation
montait à 17,2 s (Nagle et accusé de réception retardé). Sur boucle locale la durée ne bouge pas ; sur
un vrai réseau, chaque connexion évitée économise une poignée de main TCP et TLS.

### 2026-12-15, refonte (tâche 20)

PERF-03 (`... --test bench -- --ignored --nocapture --test-threads 1 perf_03`), mémoire max du
processus pour 3 x 1 Gio à 8 connexions, selon la file connexions -> écrivain (blocs par
téléchargement) :

| File | Mémoire max (Mio) | Débit (Mio/s) |
|---|---|---|
| 64 (avant) | 175, 164 | 468, 596 |
| 64, `MALLOC_ARENA_MAX=2` | 147, 146 | 424, 532 |
| 8 | 70, 67 | 661, 661 |
| 4 (retenu) | 58, 59, 58 | 661, 676, 592 |

Cause : chaque bloc est un morceau lu par hyper (jusqu'à quelques centaines de Kio), 64 par
téléchargement. Les arènes de glibc ne pèsent qu'environ 20 Mio.
B-01 à B-03 le même jour, file 4 contre 64 : B-03 médiane 21 Mio contre 51 ; débit 1 Gio à 8
connexions 514 Mio/s contre 429 (machine bruitée : `dd` 448 et 507 Mio/s) ; PERF-02 23,8 % contre
20,8 % d'un coeur (dans le bruit). Écritures par Gio à une connexion : 10 581 contre 4 752 (blocs
plus petits) : regrouper les écritures contiguës (tâche 21).

### 2026-12-15, refonte (tâche 21)

`sync_data` tous les 256 Mio au lieu de 64 (toujours au moins toutes les 2 s). B-01 en 1 Gio, deux
exécutions de 5 mesures : processeur par Gio 1,58 et 2,03 s à 1 connexion (2,26 et 2,66 s avec 64 Mio
le même jour), 2,56 et 2,92 s à 8 connexions (2,93 et 3,18 s). Débit non concluant : machine chargée
(pression d'E/S vers 11 %, `dd` entre 208 et 1 227 Mio/s d'une exécution à l'autre). PERF-02 : 18,4 et
20,6 % d'un coeur. A refaire sur une machine au repos, sur ext4 et sous Windows (recette) ; le reste
du processeur à 100 Mo/s vient du temps système des écritures (LUKS, btrfs) et du limiteur.
Regrouper les blocs contigus d'un segment demanderait un tampon par connexion (de la mémoire reprise
à PERF-03) : pas fait tant que la mesure ne le justifie pas.

### 2026-12-15, refonte (tâche 22) : interface à 10 000 éléments

Aperçu sans Tauri (`npm run dev`, mode développement de Svelte), Chromium sans affichage, fenêtre
1180 x 740, `http://127.0.0.1:5173/?elements=10000` (10 000 éléments de plus, dont 20 en cours ;
progression toutes les 200 ms). Mesure : trace Chromium (`devtools.timeline`) sur 5 s, somme des
tâches du fil principal du rendu. Les métriques `Performance.getMetrics` de CDP (`ScriptDuration`)
donnaient 91 % : chiffre faux, à ne pas utiliser.

| | Fil principal (5 s) | Tâche la plus longue |
|---|---|---|
| liste vide | 3,5 à 3,7 % | 4,8 ms |
| 10 000 éléments, avant | 11,6 % | 20,2 ms |
| 10 000 éléments, après | 4,4 % | 4,5 ms |

Cause : chaque tick incrémentait la révision unique du store, donc la liste filtrée, les compteurs, le
résumé, la sélection et l'index de la ligne courante reparcouraient 10 000 éléments 5 fois par
seconde. Correction : deux révisions (structure et progression) ; seules les lignes visibles, le
détail et le résumé (limité aux éléments en mouvement) lisent la progression. Un ajout se place par
recherche dichotomique au lieu de retrier toute la liste. Après correction : recherche 6 frappes
108 ms de script (18 ms par frappe), défilement par pas de 2 000 px environ 22 ms par pas, ouverture
jusqu'aux lignes 1,1 s ; nombre de noeuds stable (1 840 après ramasse-miettes, trois allers-retours).
A refaire dans WebKitGTK et WebView2 avec l'application compilée (recette en VM).

### 2026-12-15, refonte (tâche 23) : taille

Le paquet contient le binaire `tresse-desktop` (interface embarquée), `tresse-host` (0,5 Mio), les
icônes et les licences : le binaire domine. `cargo build --release -p tresse-desktop`, tailles du
binaire (sans symboles) et compressé :

| Profil | Brut | gzip -9 | xz -6 | Compilation |
|---|---|---|---|---|
| `lto = "thin"` (retenu) | 19,18 Mio | 7,66 Mio | 5,51 Mio | 4 min 44 s |
| `lto = "fat"` | 18,20 Mio | 7,36 Mio | 5,36 Mio | 6 min 53 s |
| `fat` + `opt-level = "s"` pour 18 crates d'interface | 17,71 Mio | 7,16 Mio | 5,28 Mio | (cache) |

Écarté : une fois compressé, le gain tient en 0,15 à 0,5 Mio (3 à 7 %) pour 45 % de compilation en
plus (installation depuis les sources) et une liste de crates à tenir. Répartition (`nm` sur le profil
`profiling`) : `.text` 14,3 Mio ; Tauri 1,45, Tokio 1,2, SQLite 1,2, zbus 0,5, rustls 0,4 Mio.
Polices de l'interface : JetBrains Mono réduite au latin et au latin étendu, woff2 seul (les copies
`.woff` ne servent à aucune des deux vues web) : 316 -> 174 Kio ; interface compilée 828 -> 644 Kio.
