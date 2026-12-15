#!/bin/bash
# Montage de la vidéo d'installation Linux (sur l'hôte), à partir des prises de tournage.py (une
# par plan) : coupes, accélérations, flous (vignettes de YouTube), zoom sur le README et le
# terminal, légendes et cartes aux couleurs de Tresse (video/commun/legendes.ts,
# docs/visual-style.md). Même principe que video/installation-windows/montage.sh.
# Usage : montage.sh <dossier des prises> <dossier de sortie>
# Les temps sont ceux des prises du 2026-12-15, relevés sur des planches d'images : à reprendre
# après un nouveau tournage. Les étoiles tapées à l'invite de sudo sont floutées.
set -euo pipefail
PRISES=$1
SORTIE=$2
ICI=$(cd "$(dirname "$0")" && pwd)
RACINE=$(cd "$ICI/../.." && pwd)
TRAVAIL="$SORTIE/travail-linux"
mkdir -p "$TRAVAIL"

# Vitesse du passage accéléré de l'installation (reprise dans la légende l2b) et du suivi (l10).
VITESSE_APT=2.5
VITESSE_SUIVI=4
sed -e "s/accéléré xVITESSE)\", \"detail\": \"Paquet/accéléré x$VITESSE_APT)\", \"detail\": \"Paquet/" \
  -e "s/accéléré xVITESSE)\", \"detail\": \"Suivi/accéléré x$VITESSE_SUIVI)\", \"detail\": \"Suivi/" \
  -e "s/Vidéo de DUREE/Vidéo de ${DUREE:-DUREE}/" "$ICI/legendes.json" > "$TRAVAIL/legendes.json"
if grep -q 'VITESSE\|DUREE' "$TRAVAIL/legendes.json"; then
  echo "[!] légendes : vitesse ou durée non remplacée (DUREE=\"2 min 30\" $0 ...)" >&2
fi
node "$RACINE/video/commun/legendes.ts" "$TRAVAIL/legendes.json" "$TRAVAIL/legendes"

# Zones floutées (x:y:largeur:hauteur:début:fin, temps de la prise).
YOUTUBE=1370:180:550:860          # suggestions à droite du lecteur
YOUTUBE_9C=1445:180:475:860       # les mêmes, à droite de la fenêtre de Celluloid (9c)
MOT_DE_PASSE=960:500:340:46:15.7:17.8  # étoiles tapées à l'invite de sudo (longueur du mot de passe)
# Zooms (largeur:hauteur:x:y, agrandis en 1920x1080).
README=1280:720:120:90            # x1,5 sur la section Linux du README
TERMINAL=1120:630:560:280         # x1,7 sur le terminal

# prise|début|fin|vitesse|zoom|flous (séparés par des virgules)|légende
plans=(
  "1-copier|2.2|7.2|1|$README||l1"
  "2-installer|2.5|14.6|1.5|$TERMINAL||l2"
  "2-installer|14.6|17.7|1|$TERMINAL|$MOT_DE_PASSE|l2a"
  "2-installer|17.7|28.4|$VITESSE_APT|$TERMINAL||l2b"
  "2-installer|28.4|31.5|1|$TERMINAL||l2c"
  "3-ouvrir|3.8|10.5|1.5|||l3"
  "3-ouvrir|10.5|15.5|5|||l3"
  "3-ouvrir|15.5|17.0|1|||l3"
  "4a-reglages|3.0|7.6|1|||l4"
  "4b-navigateur|2.0|5.5|1|||l4"
  "4c-ajouter|1.0|8.0|1.25|||l4"
  "5-module|2.0|4.6|1|||l5"
  "5-module|4.6|11.0|1|||l5a"
  "6a-extensions|1.5|6.5|1|||l6"
  "6b-relie|1.0|7.2|1|||l6"
  "7a-youtube|14.8|28.3|2.5||$YOUTUBE:22.8:99|l7"
  "7a-youtube|28.3|34.0|1||$YOUTUBE:0:99|l7"
  "7b-telecharger|1.5|9.5|1.25||$YOUTUBE:0:99|l8"
  "7b-telecharger|9.5|41.5|4||$YOUTUBE:0:99|l8"
  "7b-telecharger|41.5|43.5|1||$YOUTUBE:0:99|l9"
  "8-qualite|1.0|11.2|1.25||$YOUTUBE:0:99|l9"
  "9a-suivi|0|46.2|$VITESSE_SUIVI||$YOUTUBE:0:99|l10"
  "9a-suivi|48.5|50.0|1||$YOUTUBE:0:99|l11"
  "9b-dossier|2.5|9.0|1||$YOUTUBE:0:99|l11"
  "9c-video|1.0|9.4|3||$YOUTUBE:0:99|l11"
  "9c-video|9.4|13.5|1||$YOUTUBE:0:9.4,$YOUTUBE_9C:9.4:99|l11"
)

liste="$TRAVAIL/liste.txt"
: > "$liste"
n=0
for plan in "${plans[@]}"; do
  IFS='|' read -r prise debut fin vitesse zoom flous legende <<< "$plan"
  n=$((n + 1))
  graphe="[0:v]setpts=PTS-STARTPTS,trim=start=$debut:end=$fin,setpts=PTS-STARTPTS,fps=30[v0]"
  courant=v0
  i=0
  if [ -n "$flous" ]; then
    IFS=',' read -ra zones <<< "$flous"
    for zone in "${zones[@]}"; do
      IFS=':' read -r x y l h t0 t1 <<< "$zone"
      i=$((i + 1))
      a=$(awk -v t="$t0" -v d="$debut" 'BEGIN { print t - d }')
      b=$(awk -v t="$t1" -v d="$debut" 'BEGIN { print t - d }')
      graphe="$graphe;[$courant]split[b$i][c$i];[c$i]crop=$l:$h:$x:$y,gblur=sigma=26:steps=3[f$i];[b$i][f$i]overlay=$x:$y:enable='between(t,$a,$b)'[v$i]"
      courant=v$i
    done
  fi
  if [ -n "$zoom" ]; then
    IFS=':' read -r l h x y <<< "$zoom"
    graphe="$graphe;[$courant]crop=$l:$h:$x:$y,scale=1920:1080:flags=lanczos[z]"
    courant=z
  fi
  graphe="$graphe;[$courant]setpts=PTS/$vitesse,fps=30[r];[r][1:v]overlay=0:0:shortest=1,format=yuv420p[sortie]"
  ffmpeg -v error -y -i "$PRISES/$prise.ts" -loop 1 -i "$TRAVAIL/legendes/$legende.png" \
    -filter_complex "$graphe" -map "[sortie]" -an -shortest -c:v libx264 -preset fast -crf 14 \
    -r 30 "$TRAVAIL/plan$n.mp4"
  echo "file 'plan$n.mp4'" >> "$liste"
done

# Cartes de début et de fin (fondu de 0,4 s).
carte() {
  local nom=$1 duree=$2
  ffmpeg -v error -y -loop 1 -t "$duree" -i "$TRAVAIL/legendes/$nom.png" \
    -vf "fps=30,format=yuv420p,fade=t=in:st=0:d=0.4,fade=t=out:st=$(awk -v d="$duree" 'BEGIN { print d - 0.4 }'):d=0.4" \
    -an -c:v libx264 -preset fast -crf 14 -r 30 "$TRAVAIL/$nom.mp4"
}
carte debut 3.5
carte fin 4.5
{ echo "file 'debut.mp4'"; cat "$liste"; echo "file 'fin.mp4'"; } > "$TRAVAIL/tout.txt"

# Assemblage : MP4 H.264 lisible partout (moins de 10 Mo : pièce jointe GitHub), affiche.
ffmpeg -v error -y -f concat -safe 0 -i "$TRAVAIL/tout.txt" -c:v libx264 -preset slow -crf 26 \
  -pix_fmt yuv420p -movflags +faststart "$SORTIE/installation-linux.mp4"
# Affiche du README : carte avec bouton lecture, en 1280x720.
ffmpeg -v error -y -i "$TRAVAIL/legendes/affiche.png" -frames:v 1 -q:v 3 -vf scale=1280:-1 \
  "$SORTIE/installation-linux.jpg"
ls -l "$SORTIE"/installation-linux.*
ffprobe -v error -show_entries format=duration -of csv=p=0 "$SORTIE/installation-linux.mp4"
