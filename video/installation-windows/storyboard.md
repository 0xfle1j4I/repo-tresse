# Vidéo : installer Tresse sur Windows (README)

Public : lecteurs du README. Message : "une ligne dans PowerShell, sans droits administrateur, et la
vidéo est chez vous". Format : 16:9, 1920x1080, sans voix (lecture souvent muette), légendes à
l'écran. Durée visée : 70 à 90 s. Tournée dans une VM Windows 11 (libvirt, écran 1920x1080,
Microsoft Defender actif), Microsoft Edge (présent sur tout Windows 10 et 11 : rien d'autre à
installer), version publiée 0.2.0.

| Plan | Contenu | Légende |
|---|---|---|
| 0 | Carte de titre | "Installer Tresse sur Windows" - "Une ligne, sans droits administrateur" |
| 1 | README sur GitHub, section Windows, bouton "Copier" du bloc de code | 1. Copier la ligne du README |
| 2 | Menu Démarrer, "powershell", Entrée (fenêtre ordinaire) | 2. Ouvrir PowerShell, sans administrateur |
| 3 | Clic droit pour coller, Entrée ; le script télécharge, vérifie l'empreinte, installe | 3. Coller, Entrée : téléchargement, empreinte vérifiée, installation |
| 4 | Menu Démarrer > Tresse : la fenêtre s'ouvre, "Navigateur : extension en attente" | Tresse est installé |
| 5 | Réglages > Navigateur > Microsoft Edge > Ajouter l'extension | 4. Ajouter l'extension à Edge |
| 6 | edge://extensions collé, Mode développeur, Charger l'extension décompressée, Ctrl+L, Ctrl+V, Entrée | Le dossier est copié par Tresse |
| 7 | Icône de Tresse épinglée : "Relié à Tresse" | L'extension est reliée |
| 8 | YouTube, bouton "Télécharger cette vidéo" | 5. Sur la vidéo : Télécharger cette vidéo |
| 9 | Premier usage : installation des outils vidéo puis analyse (accéléré), qualité, Télécharger | Choisir la qualité |
| 10 | Suivi (accéléré), Terminé, Ouvrir le dossier | Terminé : Téléchargements\Tresse\Vidéos |
| 11 | Carte de fin | Tresse 0.2.0 ; crédit Big Buck Bunny |

Aucun avertissement SmartScreen à montrer : la commande télécharge l'installateur sans marque
"provenant d'Internet" (Mark-of-the-Web), et l'installateur est vérifié par son empreinte SHA-256.
Au montage, flous : la météo de la barre des tâches, les suggestions de la barre d'adresse et de
YouTube (vignettes d'autres chaînes), l'avatar du profil Edge.

Vidéo de démonstration : "Big Buck Bunny" (c) Blender Foundation, licence CC BY 3.0
(https://peach.blender.org), chaîne officielle Blender sur YouTube.

Rejouer (VM dédiée, jamais sur un poste de travail : la préparation efface les données de Tresse) :
1. une fois : Edge ouvert une première fois (écrans d'accueil passés), zoom 125 % sur github.com ;
   `C:\tresse-tournage\ffmpeg` = ffmpeg pour Windows avec gdigrab (celui des outils de Tresse
   convient) ;
2. `preparation.cmd` dans la session de l'utilisateur (`vm.session`) : désinstalle Tresse, efface ses
   données et ses téléchargements ; retirer l'extension à la main dans `edge://extensions`
   (Supprimer, Mode développeur coupé) ; installer les outils vidéo avant de filmer (un premier
   usage hors prise), sinon l'analyse dure 2 à 3 min ;
3. sur l'hôte, un récepteur des prises (PUT sur `192.168.122.1:8766`), puis
   `python3 -I -B tournage.py <plan>` pour chaque plan, dans l'ordre, avec une image de contrôle
   entre deux plans (`vm.capture`) ; `essai <plan>` rejoue les gestes sans filmer ;
4. `montage.sh <dossier des prises> <dossier de sortie>` : temps relevés sur des planches d'images
   (`ffmpeg ... select='gte(t,N)'` puis `magick montage`), à reprendre après un nouveau tournage.

Pièges rencontrés (tournage du 2026-12-15) :
- la lecture YouTube 1080p60, décodée sans GPU, sature la VM : la capture n'écrit plus rien ; mettre
  la vidéo en pause (touche multimédia `audioplay`, sans changer de fenêtre) ;
- l'agent invité peut rendre la sortie d'une ancienne commande (numéro de processus réutilisé) :
  juger sur le fichier reçu, pas sur la sortie de `curl` ;
- `taskkill /im ffmpeg.exe` arrête aussi le ffmpeg de Tresse : ne pas filmer pendant une fusion ;
- l'Explorateur met 3 à 4 s à se dessiner ; le premier clic sur une icône de la barre des tâches
  après un sélecteur de fichiers peut ne rien ouvrir ;
- Edge ouvre une nouvelle fenêtre sur la page d'accueil (actualités, météo de la ville) : floutée.
