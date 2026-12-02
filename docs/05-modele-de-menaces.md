# Modèle de menaces de Tresse v1

Version 1 (2026-11-30). À relire à la fin de chaque phase qui touche une frontière de confiance, et avant
chaque version publique (skill `security-check`).

Méthode : on liste ce qui a de la valeur (actifs), qui peut agir (sources de menace), où passent les
données (frontières), puis chaque menace avec sa parade et la preuve qui la vérifie (test, comportement
du catalogue `04-comportements.md`, ou contrôle CI).

## 1. Actifs

| ID | Actif | Pourquoi il compte |
|---|---|---|
| A1 | Fichiers de l'utilisateur | Pas d'écrasement, pas d'écriture hors des dossiers choisis, pas de fichier corrompu pris pour complet |
| A2 | Sessions web (cookies, Authorization) transmises par l'extension | Un cookie volé = compte volé |
| A3 | Intégrité du poste | Aucune exécution de code non voulue (outils, mises à jour, fichiers téléchargés) |
| A4 | Vie privée | Historique des adresses, titres, journaux ; les URL contiennent souvent des jetons |
| A5 | Disponibilité | L'application ne plante pas et ne sature ni le disque, ni la mémoire, ni le processeur |
| A6 | Chaîne de distribution | Binaires publiés, clés de signature, manifeste des outils |

## 2. Sources de menace et points d'entrée

| ID | Source | Point d'entrée |
|---|---|---|
| S1 | Serveur distant malveillant ou compromis | Réponses HTTP : en-têtes, redirections, corps, noms de fichiers |
| S2 | Page web malveillante | Contenu des onglets lu par le script de contenu, flux repérés, titres |
| S3 | Réseau hostile (Wi-Fi public, proxy) | Trafic HTTP/HTTPS |
| S4 | Autre compte de la même machine | Tubes nommés Windows (espace de noms global), fichiers partagés |
| S5 | Programme du même compte | Hors modèle (il a déjà tous les droits de l'utilisateur) ; on évite seulement de lui faciliter la tâche |
| S6 | Chaîne d'approvisionnement | Crates, paquets npm, actions GitHub, binaires yt-dlp / Deno / ffmpeg, mises à jour de Tresse |
| S7 | Données locales abîmées | Base SQLite, réglages, fichiers partiels modifiés ou tronqués |
| S8 | Contenu affiché par la WebView | Titres, noms de fichiers, messages d'erreur de serveurs |

## 3. Frontières de confiance

```
Page web --(DOM)--> script de contenu --(runtime.sendMessage)--> service worker
   --(messagerie native, stdin/stdout)--> tresse-host --(canal local + HMAC)--> application
Application --(HTTPS/HTTP)--> serveurs distants
Application --(processus, arguments)--> yt-dlp / Deno / ffmpeg
Application --(fichiers)--> dossiers de l'utilisateur, base SQLite, journaux
Interface WebView --(commandes Tauri, capacités)--> coeur Rust
```

Chaque flèche est une frontière : tout ce qui la traverse est analysé (types stricts), borné (taille,
nombre, durée) et jamais exécuté.

## 4. Menaces et parades

| ID | Source | Menace | Parade | Preuve |
|---|---|---|---|---|
| T01 | S1 | Nom de fichier avec `../`, `\`, chemin absolu, nom réservé Windows (CON, NUL...), `:` (flux alternatif NTFS) | Garder le dernier composant, nettoyer selon les règles Windows ET Linux, noms réservés préfixés, longueur bornée | ENG-07, fuzz `file_name` |
| T02 | S1 | Usurpation d'extension par caractère de direction (U+202E : "photo\u{202E}gpj.exe") | Retirer les caractères de contrôle et de direction, normaliser NFC | NEW-06 |
| T03 | S1 | Écrasement d'un fichier existant ou course entre deux téléchargements du même nom | Réservation du nom final par création exclusive, puis renommage | ENG-07, NEW-05 |
| T04 | S1 | Redirection qui emporte les cookies vers un autre site, un autre port ou en clair (https -> http) | Comparaison schéma + hôte + port ; cookies retirés au premier changement | BRW-01, NEW-02 |
| T05 | S1 | Boucle ou chaîne infinie de redirections, redirection vers `file:` ou `ftp:` | 10 sauts au plus, http/https seulement | test moteur |
| T06 | S1 | Serveur lent (un octet toutes les 29 s), en-têtes géants, réponse sans fin | Délai par lecture (30 s), limites d'en-têtes de hyper, taille annoncée respectée, débit minimal surveillé | test faux serveur |
| T07 | S1 | Contenu qui change entre deux reprises (mélange de deux versions) | ETag / Last-Modified comparés, If-Range sur chaque reprise | NEW-03 |
| T08 | S1 | Plage d'octets mensongère (Content-Range décalé) | Vérification de 206 + début de plage exact | ENG-04 |
| T09 | S1 | Page d'erreur HTML enregistrée à la place du fichier | Détection text/html non pièce jointe | ENG-08, REL-03 |
| T10 | S1 | Fichier exécutable lancé par erreur | Mark-of-the-Web (Windows), aucun bit exécutable (Linux), confirmation avant d'ouvrir un exécutable | NEW-07, NEW-16 |
| T11 | S1, S5 | Bombe de décompression | Décompression HTTP désactivée ; archives d'outils bornées | ADR-0004, NEW-12 |
| T12 | S2 | La page fabrique un faux lecteur vidéo pour faire analyser une adresse choisie, avec les cookies du navigateur (contournement de SameSite par yt-dlp) | Analyse anticipée sans cookies ; cookies seulement sur clic explicite | NEW-09 |
| T13 | S2 | Script de contenu compromis qui envoie des messages arbitraires au service worker | Vérification de `sender.id` et de l'origine, schéma des messages, bornes | NEW-13, BRW-06 |
| T14 | S2 | Téléchargement imposé sans action de l'utilisateur | Fenêtre de confirmation visible pour toute requête de l'extension | NEW-22 |
| T15 | S2, S8 | Titre de page ou nom de fichier contenant du HTML ou du script affiché dans l'interface | Svelte échappe par défaut ; interdiction de `{@html}` et `innerHTML` (lint + revue) ; CSP stricte | ADR-0002 |
| T16 | S3 | Interception TLS | rustls, vérification obligatoire, magasin du système ; aucune option pour la désactiver | ADR-0004 |
| T17 | S3 | Téléchargement HTTP en clair modifié en route | Avertissement visible "connexion non chiffrée" (fenêtre de capture, Suivi), y compris après une redirection vers http ; vérification d'empreinte possible si fournie | `only_plain_http_is_unencrypted`, `plain_http_and_local_addresses_are_flagged_even_after_a_redirect` |
| T18 | S4 | Tube nommé créé d'abord par un autre compte pour recevoir les cookies | `first_pipe_instance`, poignée de main HMAC mutuelle | NEW-10 |
| T19 | S4 | Lecture des fichiers partiels ou de la base par un autre compte | Dossiers de données de l'utilisateur (droits hérités), socket 0600 | test d'intégration Linux |
| T20 | S6 | Crate piégée, typosquattée ou inventée | Vérification avant ajout (nom, auteur, âge > 72 h, licence), `cargo deny`, `cargo audit`, `Cargo.lock` commité, hooks rust-guard | CI |
| T21 | S6 | Paquet npm piégé (front, extension) | Peu de dépendances, `package-lock.json`, `npm audit`, `npm ci`, pas de script `postinstall` non lu | CI |
| T22 | S6 | Action GitHub compromise | Actions officielles seulement, épinglées par SHA, permissions minimales | CI |
| T23 | S6 | Binaire yt-dlp, Deno ou ffmpeg piégé | Versions épinglées, SHA-256 intégrés, signature GPG de yt-dlp vérifiée à la mise à jour | NEW-11 |
| T24 | S6 | Mise à jour de Tresse piégée | Signature minisign obligatoire, clé privée en secret d'environnement protégé | NEW-20 |
| T25 | S1, S6 | Injection d'options dans yt-dlp par une adresse ou un titre | Tableau d'arguments, `--` avant l'adresse, titre nettoyé et `%` échappé, jamais `--exec`, pas de shell | ADR-0007 |
| T26 | S6 | Fichier batch Windows lancé avec des arguments (CVE-2024-24576, "BatBadBut") | Jamais de `.bat` / `.cmd` ; seulement des `.exe` par chemin absolu ; Rust à jour | revue + test |
| T27 | S7 | Base ou réglages abîmés qui empêchent le démarrage | Lecture tolérante, entrée illisible ignorée et signalée, base mise de côté | NEW-17, NEW-18 |
| T28 | S7 | Coupure de courant : fichier partiel avec des trous comptés comme reçus | `sync_data` avant toute validation de progression | NEW-04 |
| T29 | S1, S2 | Saturation : milliers de liens, réponses énormes, analyses en boucle | Bornes NEW-08, 2 analyses d'arrière-plan au plus, cache borné | NEW-08 |
| T30 | S5 | Secrets dans les journaux (cookies, jetons dans l'URL) | Type `RedactedUrl`, en-têtes jamais journalisés | NEW-14 |
| T31 | S3, S1 | Proxy ou serveur qui redirige vers une adresse interne (routeur, 127.0.0.1) | Le téléchargement suit l'action de l'utilisateur ; l'analyse anticipée ne vise que les sites vidéo connus et les flux déjà chargés par la page ; adresses privées signalées dans la fenêtre de confirmation (adresse donnée et adresse finale ; IP littérales et noms locaux, sans résolution DNS) | `local_network_addresses_are_recognised`, `plain_http_and_local_addresses_are_flagged_even_after_a_redirect` |
| T32 | S2 | Interface WebView détournée pour appeler des commandes sensibles | Capacités par fenêtre, aucune URL distante, commandes restreintes par fenêtre, validation des arguments côté Rust | ADR-0002 |

## 5. Risques acceptés (à revoir)

- S5 (programme du même compte) peut lire le secret du canal local et la base : c'est le modèle de tous
  les logiciels de bureau ; le trousseau du système limite seulement l'exposition des cookies.
- Mark-of-the-Web écrit "à la main" (flux Zone.Identifier) plutôt que par `IAttachmentExecute::Save` :
  l'appel officiel suit les stratégies de l'entreprise et déclenche l'antivirus, mais demande du COM, donc
  du code `unsafe`. Décidé pour la v1 (ADR-0015) : flux écrit en Rust sûr, sur le fichier partiel avant
  son nom final (aucun instant sans marque) ; à revoir avant la v2.
- Sous Linux, le nom d'origine en attribut étendu (user.xdg.origin.url) est désactivé par défaut : utile
  pour retrouver une source, mais Chromium a cessé de l'écrire pour des raisons de vie privée.

## 6. Exigences dérivées (rappel)

Toute nouvelle fonctionnalité répond à ces questions dans sa PR :
1. Quelle frontière traverse-t-elle, et quelles données ?
2. Où sont les bornes (taille, nombre, durée) ?
3. Que se passe-t-il si l'autre côté ment, se tait ou coupe au milieu ?
4. Qu'est-ce qui est journalisé, et est-ce sans secret ?
5. Quel test le prouve ?
