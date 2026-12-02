#!/bin/bash
# Remise à zéro de la VM avant le tournage (à lancer DANS la VM). Mot de passe sudo : 1re ligne de
# l'entrée standard. Le paquet Tresse_0.1.0_amd64.deb doit être dans ~/Downloads.
set -u
read -r motdepasse
export DISPLAY=:0
wmctrl -c "Mozilla Firefox"; sleep 3; pkill -x firefox
pkill -x tresse-desktop; pkill -x thunar; pkill -x xfce4-terminal; pkill -f celluloid; pkill -x vlc; sleep 1
echo "$motdepasse" | sudo -S -p "" apt-get remove -y --purge tresse >/dev/null 2>&1
rm -rf ~/.local/share/app.tresse.desktop ~/.cache/app.tresse.desktop ~/.config/app.tresse.desktop \
  ~/Downloads/Tresse
find ~/.mozilla ~/.librewolf ~/.config -name "app.tresse.hote.json" -delete 2>/dev/null
xrandr --output Virtual-1 --mode 1920x1080
# Firefox ouvert puis fermé proprement : pas de bandeau "restaurer les onglets" au tournage.
(setsid firefox about:blank >/dev/null 2>&1 &); sleep 6; wmctrl -c "Mozilla Firefox"; sleep 3
xdotool mousemove 960 540
test -f ~/Downloads/Tresse_0.1.0_amd64.deb && ! dpkg -s tresse >/dev/null 2>&1 && echo "[+] prêt"
