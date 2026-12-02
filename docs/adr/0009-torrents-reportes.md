# ADR-0009 : Torrents hors du périmètre de la v1

- Statut : acceptée (décision du propriétaire, 2026-11-30)
- Date : 2026-11-30
- Décideurs : propriétaire du projet

## Contexte
IDM-REA 1.1.0 gère les liens magnet et les fichiers .torrent avec MonoTorrent (environ 2 600 lignes et
une fenêtre dédiée). Le propriétaire a décidé de laisser cette fonctionnalité de côté pour l'instant.

État d'un candidat pour plus tard (vérifié le 2026-11-30) : `librqbit` 9.1.0 (2026-10-29, Apache-2.0)
gère magnet, DHT, UPnP, uTP, IPv6, PEX, la sélection de fichiers, la reprise sans revérification et les
limites de débit ; son README ne mentionne ni le chiffrement du protocole (MSE/PE) ni BitTorrent v2, ni
de limite de ratio ; 13 % de l'API documentée (https://github.com/ikatson/rqbit).

## Décision
- Aucune dépendance ni aucun code BitTorrent dans la v1.
- L'extension laisse les liens magnet au navigateur, et `.torrent` sort de la liste des types capturés
  par défaut (un fichier .torrent reste téléchargeable comme n'importe quel fichier si l'utilisateur le
  demande).
- Aucune association de fichiers ou de protocole (`magnet:`) n'est enregistrée.
- L'import d'IDM-REA ignore `torrents.json` et le signale à l'utilisateur.
- Le domaine garde un point d'extension : `DownloadKind` est une énumération `#[non_exhaustive]`.

## Conséquences
- Aucun port réseau entrant ouvert par l'application en v1 (surface d'attaque réduite d'autant).
- Les utilisateurs d'IDM-REA qui utilisaient les torrents doivent garder un autre client pour l'instant.

## Vérification
Revue à la fin de la v1 : nouvelle ADR qui compare librqbit et libtorrent (FFI) sur chiffrement,
BitTorrent v2, maintenance et licence.
