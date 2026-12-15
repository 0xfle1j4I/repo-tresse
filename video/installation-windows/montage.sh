#!/bin/bash
# Montage de la vidéo d'installation Windows (sur l'hôte), à partir des prises de tournage.py (une
# par plan) : coupes, accélérations, flous (page d'accueil d'Edge avec actualités et météo,
# suggestions de la barre d'adresse et de YouTube), zoom sur PowerShell, légendes et cartes aux
# couleurs de Tresse (video/commun/legendes.ts, docs/visual-style.md).
# Usage : montage.sh <dossier des prises> <dossier de sortie>
# Les temps sont ceux des prises du 2026-12-15, relevés sur des planches d'images : à reprendre
# après un nouveau tournage. Les prises sont à cadence variable (gdigrab, 12 à 17 images/s) : tout
# est remis à 30 images/s.
set -euo pipefail
PRISES=$1
SORTIE=$2
ICI=$(cd "$(dirname "$0")" && pwd)
RACINE=$(cd "$ICI/../.." && pwd)
TRAVAIL="$SORTIE/travail-windows"
mkdir -p "$TRAVAIL"

node "$RACINE/video/commun/legendes.ts" "$ICI/legendes.json" "$TRAVAIL/legendes"

# Zones floutées (x:y:largeur:hauteur:début:fin, temps de la prise).
YOUTUBE=1355:138:555:895          # suggestions à droite du lecteur
TERMINAL=1280:720:124:170         # zoom x1,5 sur la fenêtre PowerShell
# Autour de l'Explorateur (408..1532 x 200..838), qui s'ouvre à 10,2 s dans 10b.
autour() { echo "1534:138:376:895:$1:99,1355:138:179:60:$1:99,1355:840:179:190:$1:99"; }
EXPLORATEUR=$(autour 10.2)
EXPLORATEUR_10C=$(autour 0)

# prise|début|fin|vitesse|zoom|flous (séparés par des virgules)|légende
plans=(
  "1-copier|3.3|8.9|1|||l1"
  "2-powershell|3.1|17.6|2|||l2"
  "3-coller|3.0|6.0|1|$TERMINAL||l3"
  "3-coller|6.0|25.9|4|$TERMINAL||l3a"
  "3-coller|25.9|28.6|1|$TERMINAL||l3b"
  "4-ouvrir|3.9|25.8|2.5|||l4"
  "4-ouvrir|25.8|27.5|1|||l4"
  "5a-reglages|3.6|12.5|1.75|||l5"
  "5b-navigateur|2.7|8.6|1.5|||l5"
  "5c-ajouter|3.6|7.0|1.25|||l5"
  "6a-page|3.5|9.4|1.25||0:78:1920:954:0:6.3|l6"
  "6b-developpeur|3.1|19.4|2|||l7"
  "6c-tresse|3.4|5.4|1|||l8"
  "6d-apercu|3.5|9.8|1.5|||l8"
  "6e-chemin|2.8|8.8|1.25|||l8"
  "6f-dossier|2.5|19.8|1.75|||l9"
  "7a-extensions|4.3|10.5|1.5|||l10"
  "7b-relie|3.4|14.6|1.5|||l10"
  "8a-youtube|3.8|14.5|1.75||60:78:1680:482:4.9:99|l11"
  "8b-telecharger|3.6|18.5|1.5||$YOUTUBE:0:99|l12"
  "9-qualite|4.3|12.9|1.5||$YOUTUBE:0:99|l13"
  "10a-suivi|0|41.5|5||$YOUTUBE:0:99|l14"
  "10b-dossier|2.7|10.4|1.5||$YOUTUBE:0:10.2,$EXPLORATEUR|l15"
  "10c-video|5.0|12.0|1.25||$EXPLORATEUR_10C|l15"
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
  -pix_fmt yuv420p -movflags +faststart "$SORTIE/installation-windows.mp4"
# Affiche du README : carte avec bouton lecture, en 1280x720.
ffmpeg -v error -y -i "$TRAVAIL/legendes/affiche.png" -frames:v 1 -q:v 3 -vf scale=1280:-1 \
  "$SORTIE/installation-windows.jpg"
ls -l "$SORTIE"/installation-windows.*
ffprobe -v error -show_entries format=duration -of csv=p=0 "$SORTIE/installation-windows.mp4"
