#!/bin/sh
# Après l'installation du paquet .deb (postinst : "configure" puis l'ancienne version, vide à la
# première installation) ou .rpm (%post : nombre d'installations, 2 pour une mise à jour).
# Ne modifie rien : conseils seulement. Les réglages et la liste des téléchargements (dossier
# personnel de chaque utilisateur) ne sont jamais touchés par une mise à jour.
mise_a_jour=non
case "$1" in
configure) [ -n "$2" ] && mise_a_jour=oui ;;
[2-9] | [1-9][0-9]*) mise_a_jour=oui ;;
esac
if [ "$mise_a_jour" = oui ]; then
  echo "Tresse est mis à jour ; réglages et téléchargements conservés."
  echo "S'il est ouvert, quittez-le (zone de notification > Quitter Tresse) puis relancez-le :"
  echo "la version déjà ouverte reste active jusque-là."
fi
# Installation depuis les sources (scripts/installer.sh) : son raccourci passerait avant celui du
# paquet dans le menu des applications.
for ancien in /home/*/.local/bin/tresse-desktop /root/.local/bin/tresse-desktop; do
  if [ -e "$ancien" ]; then
    echo "Attention : Tresse est aussi installé dans $ancien (depuis les sources) ; le menu des"
    echo "applications lancerait celui-là. Pour ne garder que ce paquet, lancez avec ce compte, dans"
    echo "le dossier des sources de Tresse : ./scripts/installer.sh --desinstaller"
  fi
done
exit 0
