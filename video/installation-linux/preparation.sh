#!/bin/bash
# Remise à zéro de la VM Mint avant le tournage, en root (agent invité QEMU : aucun mot de passe).
# VM dédiée seulement : désinstalle Tresse, efface ses données et les téléchargements de Tresse.
# Usage : preparation.sh [utilisateur]   (défaut : unsafe)
set -u
qui=${1:-unsafe}
maison=$(getent passwd "$qui" | cut -d: -f6)
uid=$(id -u "$qui")
x() { runuser -u "$qui" -- env DISPLAY=:0 XAUTHORITY="$maison/.Xauthority" \
  DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" XDG_RUNTIME_DIR="/run/user/$uid" "$@"; }

x wmctrl -c "Mozilla Firefox" 2>/dev/null; sleep 3
pkill -u "$qui" -x firefox; pkill -u "$qui" -x tresse-desktop; pkill -u "$qui" -x thunar
pkill -u "$qui" -x xfce4-terminal; sleep 1
DEBIAN_FRONTEND=noninteractive apt-get remove -y --purge tresse >/dev/null 2>&1
rm -rf "$maison/.local/share/app.tresse.desktop" "$maison/.cache/app.tresse.desktop" \
  "$maison/.config/app.tresse.desktop" "$maison/Downloads/Tresse"
find "$maison/.mozilla" "$maison/.config" -name "app.tresse.hote.json" -delete 2>/dev/null
x xrandr --output Virtual-1 --mode 1920x1080 2>/dev/null
# Firefox ouvert puis fermé proprement : pas de bandeau "restaurer les onglets" au tournage.
(x setsid firefox about:blank >/dev/null 2>&1 &); sleep 8; x wmctrl -c "Mozilla Firefox"; sleep 3
if ! dpkg -s tresse >/dev/null 2>&1 && [ ! -e "$maison/.local/share/app.tresse.desktop" ]; then
  echo "[+] prêt"
else
  echo "[x] Tresse est encore là"
fi
