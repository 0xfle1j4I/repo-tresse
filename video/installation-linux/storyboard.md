# Vidéo : installer Tresse sur Linux (README)

Public : lecteurs du README. Message : "une ligne dans le terminal, le mot de passe de sudo, et la
vidéo est chez vous". Format : 16:9, 1920x1080, sans voix (lecture souvent muette), légendes à
l'écran (`legendes.json`, mêmes cartes que la vidéo Windows). Durée : 2 min 15. Tournée dans la VM
Linux Mint 22.3 (Xfce, écran 1920x1080, système en anglais), Firefox 160 (navigateur par défaut de
Mint), version publiée 0.2.0 (paquet `.deb` de la publication, empreinte vérifiée).

| Plan | Contenu | Légende |
|---|---|---|
| carte | Titre | "Installer Tresse sur Linux" - "Une ligne dans le terminal, puis l'extension de Firefox" |
| 1-copier | README sur GitHub (zoom 120 %), section Linux, bouton "Copier" du bloc de code | 1. Copier la ligne du README |
| 2-installer | Terminal (Ctrl+Alt+T, zoom), Ctrl+Maj+V, Entrée ; le script télécharge le `.deb`, vérifie l'empreinte ; sudo demande le mot de passe ; apt installe (accéléré) | 2. Ouvrir un terminal, coller la ligne, Entrée ; sudo demande votre mot de passe ; Tresse 0.2.0 est installé |
| 3-ouvrir | Menu des applications, `tresse`, Entrée | 3. Ouvrir Tresse |
| 4a, 4b, 4c | Réglages > Navigateur > Ajouter l'extension (Firefox) : Tresse ouvre `about:debugging` et copie le chemin du module | 4. Ajouter l'extension à Firefox |
| 5-module | "Load Temporary Add-on..." ; dans le sélecteur : Ctrl+L, Ctrl+V, Entrée | 5. Charger un module complémentaire temporaire ; coller le chemin copié par Tresse |
| 6a, 6b | Menu Extensions, Tresse : "Relié à Tresse." | 6. L'extension est reliée à Tresse |
| 7a-youtube | Big Buck Bunny sur YouTube ; un clic lance la lecture, un second la met en pause | 7. Ouvrir une vidéo |
| 7b-telecharger | Bouton "Télécharger cette vidéo" sur le lecteur ; premier usage : yt-dlp et ffmpeg installés (21 s, accéléré) | 8. Sur la vidéo : "Télécharger cette vidéo" |
| 8-qualite | HD (720p), Télécharger | 9. Choisir la qualité, puis Télécharger |
| 9a-suivi | Suivi du téléchargement (accéléré x4), "Téléchargement terminé" | Téléchargement ; Terminé |
| 9b, 9c | "Ouvrir le dossier" (Thunar), double-clic : la vidéo s'ouvre dans Celluloid | Terminé : dossier des téléchargements, `Tresse/Vidéos` |
| carte | Fin | Tresse 0.2.0 ; crédit Big Buck Bunny |

Le mot de passe de sudo n'est jamais écrit dans un fichier ni tapé par un script : le propriétaire
de la VM le tape lui-même dans le terminal de la VM (console de virt-manager) pendant la prise ;
sudo de Mint affiche des étoiles, floutées au montage (longueur du mot de passe). Extension Firefox
non signée : module temporaire, à recharger après chaque redémarrage de Firefox (README, section
Extension). Au montage, flous : vignettes de YouTube (autres chaînes) à droite du lecteur.

Vidéo de démonstration : "Big Buck Bunny" (c) Blender Foundation, licence CC BY 3.0
(https://peach.blender.org), chaîne officielle Blender sur YouTube.

Rejouer (VM dédiée, jamais sur un poste de travail : la préparation efface les données de Tresse) :
1. réglages temporaires de la VM, à remettre après le tournage :
   - affichage 2D : dans la définition libvirt, retirer `<gl enable='yes' .../>` de `<graphics>` et
     passer `<model type='virtio' ...>` sans `<acceleration accel3d='yes'/>` (VM arrêtée, garder une
     copie de la définition d'origine : `virsh dumpxml`) ; avec virgl, kmsgrab ne voit pas l'écran ;
   - pointeur dessiné par le serveur X (sinon absent des prises kmsgrab) :
     `/etc/X11/xorg.conf.d/20-tournage-tresse.conf` (`Section "Device"`, `Driver "modesetting"`,
     `Option "SWcursor" "on"`), puis `systemctl restart lightdm` ;
   - 4 processeurs et 4 Gio de mémoire (lecture YouTube et capture décodées sans GPU) ;
2. `preparation.sh` dans la VM, en root (agent invité) : désinstalle Tresse, efface ses données et
   ses téléchargements, écran en 1920x1080, Firefox ouvert puis fermé ; ouvrir le README sur GitHub
   (zoom 120 %, section Linux) ;
3. sur l'hôte, un récepteur des prises (PUT sur `192.168.122.1:8766`), puis
   `TRESSE_PRISES=<dossier> python3 -I -B tournage.py <plan>` pour chaque plan, dans l'ordre, avec
   une image de contrôle entre deux plans (`vm.capture`) ; `essai <plan>` rejoue les gestes sans
   filmer ; `TRESSE_CONTROLE=<dossier>` garde des images de contrôle pendant le plan 7b ;
4. `DUREE="2 min 15" montage.sh <dossier des prises> <dossier de sortie>` : temps relevés sur des
   planches d'images (`ffmpeg ... fps=1/N` puis `magick montage`), à reprendre après un nouveau
   tournage ;
5. remettre la VM comme avant : retirer `20-tournage-tresse.conf` et redémarrer lightdm, redéfinir
   la VM depuis la copie de sa définition (3D), 2 processeurs et 2 Gio.

Pièges rencontrés (tournage du 2026-12-15) :
- x11grab et xwd (lecture de l'écran par le serveur X) perdent une fenêtre ouverte entièrement
  au-dessus d'une autre fenêtre de la même application (Réglages de Tresse, même une fenêtre GTK
  d'essai) : transparente avec le compositeur, noire sans ; l'écran, lui, l'affiche. D'où kmsgrab ;
- la console de virt-manager redimensionne l'écran de la VM à sa fenêtre (1896x1007) : écran remis
  en 1920x1080 avant chaque prise ; son partage du presse-papiers remplace celui de la VM (la ligne
  collée devient le contenu du presse-papiers de l'hôte) : refilmer le plan 1 juste avant le plan 2 ;
  la souris de l'hôte au-dessus de la console déplace le pointeur de la VM, et la touche Super y
  ouvre le menu : fermer la console dès que le mot de passe est tapé ;
- light-locker verrouille la session après 10 min sans activité (écran noir dans les prises) :
  `loginctl unlock-session` puis `chvt 7` (fait avant chaque prise, avec `xset s reset`) ;
- Firefox bloque la lecture automatique : la touche "k" de YouTube lance alors la vidéo au lieu de
  la mettre en pause ; avant la première lecture, l'élément vidéo n'a pas sa taille et le bouton de
  Tresse n'est pas à sa place (il est cherché dans une capture, d'après sa couleur) ;
- le micro de YouTube (recherche vocale) ouvre une demande d'autorisation si le clic tombe à côté
  du bouton de Tresse : Échap ;
- `pgrep -f 'ffmpeg.*kmsgrab'` se trouve lui-même (son `sh -c`) : motif `[f]fmpeg` ;
- `grep -c` rend le code 1 quand il compte 0 : ne pas l'utiliser comme condition de fin.
