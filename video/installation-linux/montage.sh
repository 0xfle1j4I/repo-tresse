#!/bin/bash
# Montage de la vidéo d'installation (sur l'hôte) : flou des suggestions de YouTube (vignettes
# d'autres chaînes) et d'une ligne d'historique, attentes accélérées, légendes, cartes de début et de
# fin aux couleurs de Tresse (docs/visual-style.md, police Inter).
# Usage : montage.sh <tournage.mkv> <dossier de sortie>
# Les temps des plans et des flous viennent de marques.txt (4e prise du 2026-12-02) ; à reprendre après un nouveau
# tournage.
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

# 1. Flous : vignettes de YouTube en bas à droite (dès le mode cinéma), suggestions de la barre
#    d'adresse pendant la frappe.
ffmpeg -v error -y -i "$SOURCE" -filter_complex "
  [0:v]split=4[base][a][b][c];
  [a]crop=550:120:1370:928,boxblur=24:3[va];
  [b]crop=1590:170:250:125,boxblur=24:3[vb];
  [c]crop=640:880:1280:165,boxblur=24:3[vc];
  [base][vc]overlay=1280:165:enable='between(t,47.5,57.5)'[t0];
  [t0][va]overlay=1370:928:enable='gte(t,57.5)'[t1];
  [t1][vb]overlay=250:125:enable='between(t,40.8,44)'[v]" \
  -map "[v]" -an -c:v libx264 -preset fast -crf 14 -pix_fmt yuv420p "$TRAVAIL/net.mp4"

# 2. Plans : début fin vitesse "légende" "détail".
plans=(
  "2.0|7.8|1|1. Installer le paquet|sudo apt install ./Tresse_0.1.0_amd64.deb"
  "7.8|12.6|1.5|1. Installer le paquet|sudo apt install ./Tresse_0.1.0_amd64.deb"
  "12.6|20.8|1.25|2. Lancer Tresse depuis le menu|"
  "20.8|32.2|1.25|3. Réglages > Navigateur > Ajouter l'extension|Tresse ouvre Firefox sur la bonne page"
  "32.2|41.0|1.25|L'extension est livrée avec Tresse|/usr/lib/Tresse/extension/firefox/manifest.json"
  "41.0|59.6|1.5|4. Sur la vidéo : Télécharger cette vidéo|"
  "59.6|85.7|6|Analyse de la page (accéléré x6)|Premier usage : Tresse installe yt-dlp"
  "85.7|90.2|1|5. Choisir la qualité, puis Télécharger|"
  "90.2|136.3|6|Téléchargement (accéléré x6)|"
  "136.3|147.3|1|Terminé : Téléchargements/Tresse/Vidéos|"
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
carte "$TRAVAIL/debut.mp4" 3.5 "Installer Tresse sur Linux" \
  "Le paquet, l'extension Firefox, une première vidéo" "Linux Mint 22.3, Firefox 160, Tresse 0.1.0"
carte "$TRAVAIL/fin.mp4" 4 "Tresse 0.1.0" "Plusieurs connexions, un seul fichier." \
  "Vidéo d'exemple : Big Buck Bunny (c) Blender Foundation, licence CC BY 3.0"
{ echo "file 'debut.mp4'"; cat "$liste"; echo "file 'fin.mp4'"; } > "$TRAVAIL/tout.txt"

# 4. Assemblage et livrables : MP4 H.264 (lisible partout), affiche.
ffmpeg -v error -y -f concat -safe 0 -i "$TRAVAIL/tout.txt" -c:v libx264 -preset slow -crf 24 \
  -pix_fmt yuv420p -movflags +faststart "$SORTIE/installation-linux.mp4"
ffmpeg -v error -y -ss 62 -i "$SORTIE/installation-linux.mp4" -frames:v 1 -q:v 3 \
  -vf scale=1280:-1 "$SORTIE/installation-linux.jpg"
ls -l "$SORTIE"/installation-linux.*
ffprobe -v error -show_entries format=duration -of csv=p=0 "$SORTIE/installation-linux.mp4"
