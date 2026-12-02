#!/bin/bash
# Tournage scripté dans la VM (session X :0, après preparation.sh). Mot de passe sudo : 1re ligne de
# l'entrée standard (tapé dans le terminal, invisible à l'écran). Sorties : ~/tournage/tournage.mkv et
# ~/tournage/marques.txt (secondes depuis le début de l'enregistrement, pour le montage).
set -u
read -r motdepasse
export DISPLAY=:0
VIDEO=$HOME/tournage/tournage.mkv
MARQUES=$HOME/tournage/marques.txt
mkdir -p "$HOME/tournage"; rm -f "$VIDEO" "$MARQUES"

ffmpeg -loglevel error -y -f x11grab -framerate 30 -video_size 1920x1080 -draw_mouse 1 -i :0.0 \
  -c:v libx264 -preset ultrafast -crf 16 -pix_fmt yuv420p "$VIDEO" &
enregistreur=$!
trap 'kill -INT "$enregistreur" 2>/dev/null' EXIT INT TERM
debut=$(date +%s.%N)
marque() { echo "$1 $(echo "$(date +%s.%N) - $debut" | bc)" >> "$MARQUES"; }

# Déplacement adouci du curseur (cubique), en ~0,5 s.
aller() {
  local x y
  eval "$(xdotool getmouselocation --shell)"
  awk -v x0="$X" -v y0="$Y" -v x1="$1" -v y1="$2" 'BEGIN {
    n = 28; for (i = 1; i <= n; i++) { t = i / n; e = t < .5 ? 4*t*t*t : 1 - (-2*t + 2)^3 / 2;
      printf "%d %d\n", x0 + (x1 - x0) * e, y0 + (y1 - y0) * e } }' |
    while read -r x y; do xdotool mousemove "$x" "$y"; sleep 0.016; done
}
cliquer() { aller "$1" "$2"; sleep 0.35; xdotool click 1; }
taper() { xdotool type --delay "${2:-55}" "$1"; }
attendre_fenetre() { timeout "${2:-30}" xdotool search --sync --name "$1" >/dev/null; }
# Qualités affichées : du texte sombre apparaît dans la case "HD (720p)" de la fenêtre vidéo.
attendre_qualites() {
  local fin=$((SECONDS + 150)) sombres
  while [ "$SECONDS" -lt "$fin" ]; do
    sombres=$(ffmpeg -loglevel error -f x11grab -video_size 180x24 -i :0.0+880,545 -frames:v 1 \
      -f rawvideo -pix_fmt gray - | od -An -v -tu1 | tr -s ' ' '\n' | awk '$1 != "" && $1 < 110' | wc -l)
    [ "$sombres" -gt 40 ] && return 0
    sleep 0.5
  done
  return 1
}

sleep 1.5
marque debut

# 1. Installer le paquet.
(setsid xfce4-terminal --working-directory="$HOME/Downloads" --geometry 100x24+364+200 \
  --font "DejaVu Sans Mono 15" --hide-menubar >/dev/null 2>&1 &)
attendre_fenetre "Terminal" 10; sleep 1.2
marque terminal
taper "ls"; xdotool key Return; sleep 1
taper "sudo apt install ./Tresse_0.1.0_amd64.deb"; sleep 0.5; xdotool key Return
sleep 1.4; xdotool type --delay 70 "$motdepasse"; xdotool key Return
marque installation
until dpkg -s tresse >/dev/null 2>&1; do sleep 0.3; done
sleep 2.5
marque installe
taper "exit" 90; xdotool key Return; sleep 1

# 2. Lancer Tresse depuis le menu.
marque menu
cliquer 16 1062; sleep 1.2
taper "Tresse" 130; sleep 1; xdotool key Return
attendre_fenetre "^Tresse$" 20; sleep 2.5
marque tresse

# 3. Réglages > Navigateur > Firefox.
cliquer 1437 212; attendre_fenetre "^Réglages" 10; sleep 1.5
cliquer 919 378; sleep 2.2
marque navigateur
cliquer 1224 588
attendre_fenetre "Mozilla Firefox" 30; sleep 3
wmctrl -c "Thunar"; pkill -x thunar
marque firefox

# 4. Module temporaire livré avec Tresse.
cliquer 871 332
attendre_fenetre "Select manifest" 15; sleep 1
xdotool key ctrl+l; sleep 0.4
taper "/usr/lib/Tresse/extension/firefox/manifest.json" 35; sleep 0.8; xdotool key Return
sleep 3.5
marque extension

# 5. YouTube : bouton sur le lecteur.
xdotool key ctrl+t; sleep 1
taper "https://www.youtube.com/watch?v=aqz-KE-bpKQ" 40; xdotool key Return
marque youtube
sleep 9
# Disposition par défaut (les cookies du profil sont effacés à la fermeture) : clic sur le lecteur
# (pause), puis "t" pour le mode cinéma, où le bouton de Tresse est en haut à droite du lecteur.
cliquer 690 560; sleep 1
xdotool key t; sleep 2
aller 1300 400; sleep 0.8
cliquer 1458 202
marque analyse
attendre_fenetre "Télécharger une vidéo" 20; sleep 2.5
attendre_qualites
sleep 1.5
marque qualite

# 6. Qualité 720p, Télécharger.
cliquer 960 560; sleep 1.2
cliquer 1216 830
marque telechargement
until ls "$HOME"/Downloads/Tresse/Vidéos/*.mp4 >/dev/null 2>&1; do sleep 0.5; done
attendre_fenetre "Téléchargement terminé" 30; sleep 1.5
marque termine
sleep 2.5

# 7. Ouvrir la vidéo.
cliquer 1155 680
marque ouvrir
lecteur=$(timeout 30 xdotool search --sync --name "Short Film$" | head -1)
wmctrl -i -r "$lecteur" -e 0,320,170,1280,720; wmctrl -i -a "$lecteur"
marque lecture
sleep 6
marque fin

kill -INT "$enregistreur"; wait "$enregistreur"
trap - EXIT INT TERM
cat "$MARQUES"
