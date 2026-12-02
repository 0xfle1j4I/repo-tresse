# Vidéo : installer Tresse sur Linux (README)

Public : lecteurs du README. Message : "un paquet, une extension, et la vidéo est chez vous".
Format : 16:9, 1920x1080, sans voix (lecture muette dans GitHub), légendes à l'écran. Durée visée :
70 à 90 s. Tournée dans la VM Linux Mint 22.3 (Xfce), Firefox 160, paquet `Tresse_0.1.0_amd64.deb`.

| Plan | Contenu | Légende |
|---|---|---|
| 0 | Carte de titre | "Installer Tresse sur Linux" |
| 1 | Terminal : `sudo apt install ./Tresse_0.1.0_amd64.deb` | 1. Installer le paquet |
| 2 | Menu des applications, "Tresse", ouverture | 2. Lancer Tresse |
| 3 | Réglages > Navigateur > Firefox > Ajouter l'extension | 3. Ajouter l'extension à Firefox |
| 4 | about:debugging, module temporaire `/usr/lib/Tresse/extension/firefox/manifest.json` | L'extension est livrée avec Tresse |
| 5 | YouTube, bouton "Télécharger cette vidéo" sur le lecteur | 4. Sur la vidéo : Télécharger cette vidéo |
| 6 | Analyse (accélérée), choix 720p, Télécharger | 5. Choisir la qualité |
| 7 | Suivi du téléchargement (accéléré) | Suivi en direct (accéléré) |
| 8 | Téléchargement terminé, Ouvrir, lecture | Terminé : Téléchargements/Tresse/Vidéos |
| 9 | Carte de fin | Tresse 0.1.0 ; crédit Big Buck Bunny |

Vidéo de démonstration : "Big Buck Bunny" (c) Blender Foundation, licence CC BY 3.0
(https://peach.blender.org), chaîne officielle Blender sur YouTube.

Rejouer : `preparation.sh` (remise à zéro de la VM) puis `tournage.sh` (dans la VM, session X),
puis `montage.sh` sur l'hôte. Le mot de passe de la VM n'est jamais écrit : il est lu sur l'entrée
standard.
