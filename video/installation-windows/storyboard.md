# Vidéo : installer Tresse sur Windows (README)

Public : lecteurs du README. Message : "un installateur, une extension, et la vidéo est chez vous".
Format : 16:9, 1920x1080, sans voix (lecture muette dans GitHub), légendes à l'écran. Durée visée :
80 à 100 s. Tournée dans une VM Windows 10 (libvirt, écran 1920x1080), Chrome à jour avec un profil
neuf, installateur `Tresse_0.1.0_x64-setup.exe` (construction de `main` après la recette Windows).

| Plan | Contenu | Légende |
|---|---|---|
| 0 | Carte de titre | "Installer Tresse sur Windows" |
| 1 | Téléchargements, double-clic sur l'installateur | 1. Lancer l'installateur |
| 2 | SmartScreen : Informations complémentaires > Exécuter quand même | Version d'essai non signée |
| 3 | Assistant en français, sans droits administrateur, "Lancer Tresse" | Installation pour cet utilisateur |
| 4 | Tresse s'ouvre : "Navigateur : extension en attente" | 2. Tresse s'ouvre |
| 5 | Réglages > Navigateur > Google Chrome > Ajouter l'extension | 3. Ajouter l'extension à Chrome |
| 6 | chrome://extensions, Mode développeur, Charger l'extension non empaquetée | Dossier montré par Tresse |
| 7 | Icône de Tresse : "Relié à Tresse" | L'extension est reliée |
| 8 | YouTube, bouton "Télécharger cette vidéo" | 4. Sur la vidéo : Télécharger cette vidéo |
| 9 | Analyse (accélérée), choix 720p, Télécharger | 5. Choisir la qualité |
| 10 | Suivi du téléchargement (accéléré), Terminé, Ouvrir le dossier | Terminé : Téléchargements\Tresse\Vidéos |
| 11 | Carte de fin | Tresse 0.1.0 ; crédit Big Buck Bunny |

SmartScreen est montré tel qu'un utilisateur le verra (installateur non signé, ADR-0012) : la
marche à suivre est celle de `docs/installation.md`. Au montage, flous : la météo de la barre des
tâches et les suggestions de YouTube (vignettes d'autres chaînes).

Vidéo de démonstration : "Big Buck Bunny" (c) Blender Foundation, licence CC BY 3.0
(https://peach.blender.org), chaîne officielle Blender sur YouTube.

Rejouer (VM dédiée, jamais sur un poste de travail : la préparation efface les données de Tresse
et remplace le profil Chrome) :
1. une fois : `C:\tresse-tournage\chrome-modele` = profil Chrome neuf, écrans d'accueil passés
   ("Rester déconnecté", moteur de recherche, "Non, merci"), bandeau de restauration fermé ;
   `C:\tresse-tournage\ffmpeg` = ffmpeg pour Windows (gdigrab) ; installateur dans
   `C:\tresse-tournage\Tresse_0.1.0_x64-setup.exe` ;
2. `preparation.ps1` puis `tournage.ps1`, tous deux dans la session de l'utilisateur (bureau
   visible, par exemple tâche planifiée "Interactive") ; sorties dans `C:\tresse-tournage\prise\` ;
3. `montage.sh <tournage.mkv> <marques.txt> <dossier de sortie>` sur l'hôte.

Capture : gdigrab plafonne vers 16 images/s dans cette VM (virtio-vga-gl ; ddagrab indisponible) ;
la vidéo est livrée en 30 images/s et les gestes de souris sont lents pour rester fluides.
