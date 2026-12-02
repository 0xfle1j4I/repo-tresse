#!/bin/bash
# Montage de la vidéo d'installation Windows (sur l'hôte) : flous (météo de la barre des tâches,
# suggestions de la barre d'adresse et de YouTube), attentes coupées ou accélérées, légendes, cartes
# de début et de fin aux couleurs de Tresse (docs/visual-style.md, police Inter).
# Usage : montage.sh <tournage.mkv> <dossier de sortie>
# Les temps viennent de marques.txt (1re prise du 2026-12-02) ; à reprendre après un nouveau
# tournage. La prise est à cadence variable (gdigrab, environ 18 images/s) : tout est remis à 30.
set -euo pipefail
SOURCE=$1
SORTIE=$2
ICI=$(cd "$(dirname "$0")" && pwd)
RACINE=$(cd "$ICI/../.." && pwd)
ASSETS="$RACINE/apps/tresse-desktop/ui/build/_app/immutable/assets"
INTER=$(ls "$ASSETS"/inter-latin-wght-normal.*.woff2 | head -1)
MONO=$(ls "$ASSETS"/jetbrains-mono-latin-400-normal.*.woff2 | head -1)
TRAVAIL="$SORTIE/travail"
mkdir -p "$TRAVAIL"

# Couleurs (thème sombre de Tresse).
FOND=0x090040
TEXTE=0xF4F1FF
DOUX=0xC9C2E6
ACTION=0xFFCC00

# 1. Flous : météo (toute la vidéo), suggestions de la barre d'adresse pendant la frappe, vignettes
#    d'autres chaînes sous le lecteur (mode cinéma). La légende couvre le bas à gauche.
ffmpeg -v error -y -i "$SOURCE" -filter_complex "
  [0:v]fps=30,split=4[base][a][b][c];
  [a]crop=200:40:1450:1040,boxblur=9:3[va];
  [b]crop=1650:380:115:85,boxblur=24:3[vb];
  [c]crop=580:110:1340:925,boxblur=24:3[vc];
  [base][va]overlay=1450:1040[t0];
  [t0][vb]overlay=115:85:enable='between(t,109.4,116)'[t1];
  [t1][vc]overlay=1340:925:enable='gte(t,116)'[v]" \
  -map "[v]" -an -c:v libx264 -preset fast -crf 14 -pix_fmt yuv420p "$TRAVAIL/net.mp4"

# 2. Plans : début fin vitesse "légende" "détail". drawtext lit la barre oblique inverse comme un
#    échappement : pour en afficher une, écrire "\\\\" ici (bash en garde deux dans le fichier).
plans=(
  "1.0|9.3|1|1. Lancer l'installateur|Tresse_0.1.0_x64-setup.exe, dans Téléchargements"
  "9.3|17.0|1.25|Version d'essai non signée|Informations complémentaires > Exécuter quand même"
  "17.0|44.5|3|Installation pour cet utilisateur (accéléré x3)|Sans droits administrateur"
  "44.5|47.5|1|2. Tresse s'ouvre|"
  "47.5|69.2|1.5|3. Réglages > Navigateur > Ajouter l'extension|Tresse ouvre Chrome et montre le dossier de l'extension"
  "69.2|99.4|2|Charger l'extension dans Chrome (accéléré x2)|chrome://extensions > Mode développeur > Charger l'extension non empaquetée"
  "99.4|106.5|1|L'extension est reliée à Tresse|"
  "109.4|115.0|1|4. Ouvrir une vidéo|"
  "143.0|151.6|1.25|4. Sur la vidéo : Télécharger cette vidéo|"
  "153.4|197.6|8|Analyse de la page (accéléré x8)|Premier usage : Tresse installe yt-dlp et ffmpeg"
  "197.6|213.9|1.25|5. Choisir la qualité, puis Télécharger|"
  "213.9|269.9|8|Téléchargement (accéléré x8)|"
  "269.9|282.5|1|Terminé : Téléchargements\\\\Tresse\\\\Vidéos|"
)
liste="$TRAVAIL/liste.txt"
: > "$liste"
n=0
for plan in "${plans[@]}"; do
  IFS='|' read -r debut fin vitesse legende detail <<< "$plan"
  n=$((n + 1))
  printf '%s' "$legende" > "$TRAVAIL/legende$n.txt"
  printf '%s' "$detail" > "$TRAVAIL/detail$n.txt"
  # Légende en bas à gauche, au-dessus de la barre des tâches : bloc sombre à angles nets, filet
  # jaune à gauche.
  filtre="setpts=(PTS-STARTPTS)/$vitesse,fps=30"
  if [ -n "$detail" ]; then
    filtre="$filtre,drawbox=x=40:y=874:w=10:h=136:color=$ACTION:t=fill"
    filtre="$filtre,drawtext=fontfile=$INTER:textfile=$TRAVAIL/legende$n.txt:fontsize=42:fontcolor=$TEXTE:x=74:y=900:box=1:boxcolor=$FOND@0.94:boxborderw=24"
    filtre="$filtre,drawtext=fontfile=$MONO:textfile=$TRAVAIL/detail$n.txt:fontsize=26:fontcolor=$DOUX:x=74:y=966:box=1:boxcolor=$FOND@0.94:boxborderw=18"
  else
    filtre="$filtre,drawbox=x=40:y=916:w=10:h=94:color=$ACTION:t=fill"
    filtre="$filtre,drawtext=fontfile=$INTER:textfile=$TRAVAIL/legende$n.txt:fontsize=42:fontcolor=$TEXTE:x=74:y=942:box=1:boxcolor=$FOND@0.94:boxborderw=24"
  fi
  ffmpeg -v error -y -ss "$debut" -to "$fin" -i "$TRAVAIL/net.mp4" -vf "$filtre" -an \
    -c:v libx264 -preset fast -crf 16 -pix_fmt yuv420p -r 30 "$TRAVAIL/plan$n.mp4"
  echo "file 'plan$n.mp4'" >> "$liste"
done

# 3. Cartes de début et de fin.
rsvg-convert -w 260 -h 260 "$RACINE/docs/identite/logo/tresse-symbole-sombre.svg" -o "$TRAVAIL/logo.png"
carte() {
  local sortie=$1 duree=$2 titre=$3 sous=$4 note=$5
  printf '%s' "$titre" > "$TRAVAIL/c-titre.txt"
  printf '%s' "$sous" > "$TRAVAIL/c-sous.txt"
  printf '%s' "$note" > "$TRAVAIL/c-note.txt"
  ffmpeg -v error -y -f lavfi -i "color=c=$FOND:s=1920x1080:d=$duree:r=30" -i "$TRAVAIL/logo.png" \
    -filter_complex "[0:v][1:v]overlay=(W-w)/2:250,
      drawbox=x=(iw-120)/2:y=560:w=120:h=8:color=$ACTION:t=fill,
      drawtext=fontfile=$INTER:textfile=$TRAVAIL/c-titre.txt:fontsize=84:fontcolor=$TEXTE:x=(w-tw)/2:y=600,
      drawtext=fontfile=$INTER:textfile=$TRAVAIL/c-sous.txt:fontsize=40:fontcolor=$DOUX:x=(w-tw)/2:y=720,
      drawtext=fontfile=$INTER:textfile=$TRAVAIL/c-note.txt:fontsize=26:fontcolor=$DOUX:x=(w-tw)/2:y=960,
      fade=t=in:st=0:d=0.4,fade=t=out:st=$(awk -v d="$duree" 'BEGIN { print d - 0.4 }'):d=0.4" \
    -an -c:v libx264 -preset fast -crf 16 -pix_fmt yuv420p -r 30 "$sortie"
}
carte "$TRAVAIL/debut.mp4" 3.5 "Installer Tresse sur Windows" \
  "L'installateur, l'extension Chrome, une première vidéo" "Windows 10, Google Chrome, Tresse 0.1.0"
carte "$TRAVAIL/fin.mp4" 4 "Tresse 0.1.0" "Plusieurs connexions, un seul fichier." \
  "Vidéo d'exemple : Big Buck Bunny (c) Blender Foundation, licence CC BY 3.0"
{ echo "file 'debut.mp4'"; cat "$liste"; echo "file 'fin.mp4'"; } > "$TRAVAIL/tout.txt"

# 4. Assemblage et livrables : MP4 H.264 (lisible partout), affiche.
ffmpeg -v error -y -f concat -safe 0 -i "$TRAVAIL/tout.txt" -c:v libx264 -preset slow -crf 24 \
  -pix_fmt yuv420p -movflags +faststart "$SORTIE/installation-windows.mp4"
ffmpeg -v error -y -ss 60 -i "$SORTIE/installation-windows.mp4" -frames:v 1 -q:v 3 \
  -vf scale=1280:-1 "$SORTIE/installation-windows.jpg"
ls -l "$SORTIE"/installation-windows.*
ffprobe -v error -show_entries format=duration -of csv=p=0 "$SORTIE/installation-windows.mp4"
