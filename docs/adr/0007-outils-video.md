# ADR-0007 : yt-dlp, Deno et ffmpeg en outils externes, versions épinglées et vérifiées

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
IDM-REA télécharge la dernière version (`releases/latest`) de chaque outil et la compare au fichier
d'empreintes publié au même endroit. Cela détecte une corruption, pas une version piégée : le binaire et
son empreinte viennent de la même source. De plus, `yt-dlp -U` (mise à jour hebdomadaire) remplace
l'exécutable sans passer par cette vérification.

Faits vérifiés le 2026-11-30 :
- CVE-2024-38519 (yt-dlp < 2024.07.01) : extension de sous-titres non contrôlée, écriture de fichiers
  arbitraires et traversée de chemin sous Windows ; yt-dlp lit aussi une configuration dans le dossier de
  travail (https://securitylab.github.com/advisories/GHSL-2024-090_yt-dlp/).
- CVE-2024-22423 puis CVE-2025-54072 : injection de commande via `--exec` sous Windows
  (https://osv.dev/vulnerability/CVE-2024-22423).
- yt-dlp publie `SHA2-256SUMS` et sa signature GPG `SHA2-256SUMS.sig` (README du projet, à revérifier
  au moment de coder).
- La chaîne d'approvisionnement d'un gestionnaire de téléchargements est une cible réelle : le paquet
  Linux de Free Download Manager a distribué une porte dérobée de 2020 à 2022
  (https://securelist.com/backdoored-free-download-manager-linux-malware/110465/).

## Décision
- Un manifeste `tools.toml` versionné dans le dépôt et compilé dans l'application : pour chaque outil et
  chaque système, version exacte, URL de la version (jamais `latest`) et SHA-256.
- À l'exécution : téléchargement depuis l'URL épinglée, vérification SHA-256 AVANT toute extraction,
  extraction dans un dossier temporaire avec `enclosed_name()` (pas de traversée de chemin), limites de
  taille totale et de nombre d'entrées, puis installation par renommage atomique.
- Mise à jour des outils : commande `cargo xtask update-tools` côté développeur, qui vérifie la signature
  GPG de yt-dlp avec la clé publique épinglée, calcule les empreintes et ouvre une PR. Dans
  l'application, un bouton "Rechercher une version plus récente de yt-dlp" peut faire la même
  vérification de signature (crate `pgp`, Rust pur) ; jamais `yt-dlp -U`.
- Linux : si `yt-dlp`, `ffmpeg` et `deno` du système sont présents et assez récents, l'utilisateur peut
  les choisir (réglage), sinon les outils gérés sont utilisés.
- Exécution : jamais de shell ; chemins absolus ; `--ignore-config` ; dossier de travail vide dédié ;
  `--` avant l'adresse ; jamais `--exec` ; arbre de processus tué à l'annulation (objets de tâche
  Windows, groupes de processus Unix, via `process-wrap`) ; délai maximal par analyse.

## Alternatives écartées
- Réécrire l'extraction vidéo en Rust : des milliers de sites, maintenus par la communauté yt-dlp.
- Embarquer yt-dlp dans l'installateur : mises à jour liées aux versions de l'application, et ffmpeg GPL
  à redistribuer.
- Garder `latest` + empreinte du même endroit : protection insuffisante (voir contexte).

## Conséquences
- Les sites changent souvent : il faut publier une mise à jour de `tools.toml` régulièrement (tâche
  planifiée dans la CI, PR automatique chaque semaine).
- Le bouton de mise à jour vérifiée de yt-dlp évite d'attendre une version de l'application.

## Mise en oeuvre (2026-12-01, phase 5)
- Manifeste `crates/tresse-media/tools.toml`, écrit par `cargo xtask update-tools` : yt-dlp 2026.11.23
  (Windows, Linux), Deno v2.9.8 (Windows, Linux), ffmpeg `autobuild-2026-10-31-18-18` (Windows). Pour
  ffmpeg, seul un build du dernier jour d'un mois est choisi : yt-dlp/FFmpeg-Builds les garde
  durablement, alors que les builds quotidiens disparaissent en deux semaines (adresse épinglée cassée).
- Vérification à la mise à jour : signature GPG de `SHA2-256SUMS` de yt-dlp contrôlée par `gpgv` dans un
  trousseau isolé qui ne contient que la clé épinglée `xtask/keys/yt-dlp.asc` (empreinte
  `AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581`, identique dans le dépôt de yt-dlp et sur
  keys.openpgp.org le 2026-12-01) ; chaque empreinte est recoupée avec le `digest` que GitHub calcule à
  la publication ; versions publiées depuis plus de 72 h. La crate `pgp` n'est pas ajoutée : il n'y a
  pas encore de mise à jour de yt-dlp depuis l'application.
- Installation (`tresse_media::install`) : téléchargement par le moteur HTTP de Tresse, taille annoncée
  et octets reçus bornés par la taille épinglée, SHA-256 vérifié avant toute extraction ; extraction zip
  bornée (20 000 entrées, 512 Mio par entrée, 1 Gio en tout ; un nom absolu, un lecteur, `..` ou un lien
  symbolique fait refuser l'archive entière) des seuls programmes utiles ; dossier versionné
  `<outils>/<outil>-<version>` posé par renommage, anciennes versions retirées ensuite.
- Écart : sous Linux, ffmpeg vient de la distribution (paquet recommandé par le .deb et le .rpm) :
  yt-dlp/FFmpeg-Builds ne publie pour Linux que des archives `tar.xz` (deux crates de plus), et la
  distribution suit les correctifs de sécurité. Sans ffmpeg, Tresse ne demande aucun traitement à
  yt-dlp (meilleur fichier d'un bloc, tel quel).
- Lancement (`tresse_media::process`) : process-wrap (groupe de processus sous Unix, objet de tâche et
  `CREATE_NO_WINDOW` sous Windows), dossier de travail vide dédié, variables `PYTHON*` du parent
  retirées, lignes bornées à 64 Kio, réponse JSON bornée à 64 Mio, délai d'analyse de 120 s (vidéo) et
  300 s (playlist).
- Arguments (`tresse_media::arguments`) : `--ignore-config`, `--no-plugin-dirs`, `--color never`, `--`
  avant l'adresse ; titre et chemins écrits par yt-dlp en JSON (`%(title)j`), si bien qu'un titre ne peut
  pas imiter une ligne balisée. Le titre n'entre jamais dans le modèle de nom, où yt-dlp remplace les
  variables d'environnement (`$HOME`) : yt-dlp écrit sous `tresse-<16 caractères de l'identifiant>`,
  puis Tresse renomme le fichier fini avec ses règles (nom réservé, jamais d'écrasement, marque Web
  sous Windows) ; le chemin annoncé par yt-dlp ne sert qu'à lire ce nom. Un dossier de destination qui
  contient `$` est refusé avec un message clair. Le conteneur est ramené en MP4 ou en MKV
  (`--remux-video`) avant l'intégration de la miniature : sur un vrai fichier WebM, sans cela, tout le
  téléchargement échouait (défaut déjà présent dans IDM-REA).
- Service (`tresse_service::queue::media`) : une seule installation à la fois, partagée par tout ce
  qui l'attend (bouton des réglages, analyses, vidéos ajoutées avant l'installation) ; deux analyses
  à la fois, huit en attente au plus, cache de 32 pages pendant 10 minutes ; outils dans le dossier
  local de l'application (jamais le profil itinérant de Windows), à côté des données pour une
  installation portable ; la ligne de commande n'a pas d'outils et refuse les vidéos.
- Tests : faux yt-dlp (`tresse_testkit::fake_ytdlp`, joué par le binaire de test lui-même), qui refuse
  tout appel hors contrat ; test réel facultatif (`-- --ignored`) : installation depuis GitHub, puis
  analyse et téléchargement d'un film du domaine public sur archive.org.

## Vérification
Tests : empreinte fausse -> installation refusée sans rien extraire ; archive avec `../` -> refusée ;
archive de plus de N Mo -> refusée ; faux exécutable yt-dlp de test pour le lanceur et l'analyseur de
progression ; aucune occurrence de `-U` ni de `--exec` dans le code (test de régression sur le
constructeur d'arguments).
