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
| PERF-02 : <= 10 % d'un coeur à 100 Mo/s | 16,1 % | oui | temps système des écritures (chiffrement LUKS, sommes de contrôle btrfs) compté avec le processus ; réveils du limiteur | séparer temps utilisateur et système ; regrouper les écritures (>= 1 Mio contigu) ; mesurer sur ext4 |
| PERF-03 : <= 60 Mo pour 3 x 8 connexions | 186 Mio | oui | file connexion -> écrivain de 64 blocs par téléchargement et tampons de lecture par connexion ; base mémoire du processus vers 35 Mio | réduire la file (8 blocs par connexion, comme prévu en 8.3) et mesurer le débit en même temps |
| B-05 : connexions réutilisées | 996 connexions pour 1 000 fichiers | à améliorer | la réponse de la sonde (`Range: bytes=0-0`) n'est sans doute pas lue jusqu'au bout, la connexion n'est pas rendue au pool | lire le corps de la sonde (1 octet) avant de la relâcher |
