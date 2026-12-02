# ADR-0004 : HTTP avec reqwest 0.13 (rustls), HTTP/1.1 forcé, redirections suivies à la main

- Statut : acceptée
- Date : 2026-11-30
- Décideurs : propriétaire du projet (proposition rédigée avec Claude)

## Contexte
Le moteur ouvre plusieurs connexions vers le même serveur pour télécharger des plages d'octets en
parallèle. Faits vérifiés le 2026-11-30 :
- reqwest 0.13.5 (MIT OU Apache-2.0) ; depuis la 0.13, rustls est le TLS par défaut et la vérification
  passe par le magasin de certificats du système (rustls-platform-verifier), ce qui respecte les
  autorités d'entreprise (https://seanmonstar.com/blog/reqwest-v013-rustls-default/).
- En HTTP/2, reqwest tend à garder une seule connexion TCP et à y multiplexer les requêtes
  (https://github.com/seanmonstar/reqwest/discussions/1470) : huit plages en parallèle partageraient
  alors une seule connexion et son contrôle de flux, ce qui annule l'intérêt du multi-connexions.
- IDM-REA désactive la décompression automatique (elle fausse les plages d'octets) et suit lui-même les
  redirections pour ne pas transmettre les cookies à un autre site.

## Décision
- `reqwest` avec `default-features = false` et seulement : TLS rustls, vérificateur du système,
  proxy du système. Ni gzip, ni brotli, ni deflate : le contenu n'est jamais décompressé.
- `ClientBuilder::http1_only()` pour tout le trafic de téléchargement : une connexion TCP par segment.
- `redirect::Policy::none()` ; le moteur suit au plus 10 redirections, seulement vers http/https.
  `Cookie` et `Authorization` ne suivent que si schéma, hôte et port sont identiques à l'origine, et
  jamais lors d'un passage de https à http (correction d'un défaut d'IDM-REA, qui ne comparait que
  l'hôte).
- Délais : connexion 20 s ; aucune donnée reçue pendant 30 s = connexion bloquée (délai par lecture,
  pas sur la durée totale).
- La vérification TLS ne peut pas être désactivée (aucune option, ni cachée ni de débogage) : leçon de
  la CVE-2024-51774 de qBittorrent, qui ignorait les erreurs de certificat.

## Alternatives écartées
- `hyper` directement : contrôle total, mais beaucoup plus de code (pool, TLS, proxy) à maintenir.
- `ureq` (synchrone) : simple, mais un fil par connexion et pas d'annulation coopérative.
- `isahc` / libcurl : dépendance C importante, deux piles TLS possibles.

## Conséquences
- Pas de multiplexage HTTP/2, voulu : le parallélisme vient des connexions.
- Le passage à HTTP/2 ou HTTP/3 pour un seul flux (vidéo, petit fichier) reste possible plus tard,
  mesures à l'appui.

## Vérification
Tests du faux serveur : nombre de connexions TCP ouvertes = nombre de segments actifs ; redirection
https -> http sans cookies ; redirection vers un autre port sans cookies ; boucle de redirections
refusée ; réponse compressée jamais décompressée.
