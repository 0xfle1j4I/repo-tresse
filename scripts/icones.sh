#!/usr/bin/env bash
# Icônes de l'application (T9.2) depuis docs/identite/logo/tresse-icone-app.svg :
# PNG de 16 à 512 px (raccourcis Linux, thème hicolor, extension du navigateur) et ICO de 16 à
# 256 px (Windows) ; images
# de l'installateur Windows (NSIS, BMP 24 bits) : bandeau 150x57 et panneau latéral 164x314.
# Outils : rsvg-convert (librsvg) et magick (ImageMagick 7).
#
# Usage : scripts/icones.sh
set -euo pipefail
cd "$(dirname "$0")/.."

source=docs/identite/logo/tresse-icone-app.svg
sortie=apps/tresse-desktop/src-tauri/icons
for outil in rsvg-convert magick; do
  command -v "$outil" >/dev/null || { echo "[x] $outil introuvable" >&2; exit 1; }
done

# PNG toujours en RGBA (PNG32) : Tauri refuse les PNG en palette que rsvg-convert écrit parfois.
# Sans dates dans le fichier : relancer le script ne change aucun octet.
rendre() { rsvg-convert --width "$1" --height "$1" "$source" | magick png:- -define png:exclude-chunks=date,time "PNG32:$2"; }

for taille in 16 32 48 64 128; do
  rendre "$taille" "$sortie/${taille}x${taille}.png"
done
rendre 256 "$sortie/128x128@2x.png"
rendre 512 "$sortie/icon.png"
# Icônes de l'extension du navigateur (manifeste : 16, 32, 48, 128).
for taille in 16 32 48 128; do
  rendre "$taille" "extension/static/icons/$taille.png"
done

travail=$(mktemp -d)
trap 'rm -rf "$travail"' EXIT

ico=()
for taille in 16 24 32 48 64 128 256; do
  rendre "$taille" "$travail/$taille.png"
  ico+=("$travail/$taille.png")
done
magick "${ico[@]}" "$sortie/icon.ico"
echo "[+] icônes écrites dans $sortie"

# Installateur Windows aux couleurs de Tresse (palette A) : symbole clair à droite du bandeau blanc,
# symbole sombre sur graphite dans le panneau des pages d'accueil et de fin.
logo=docs/identite/logo
nsis=apps/tresse-desktop/src-tauri/windows
rsvg-convert --width 46 --height 46 "$logo/tresse-symbole-clair.svg" >"$travail/entete.png"
magick -size 150x57 xc:'#FFFFFF' "$travail/entete.png" -gravity east -geometry +8+0 -composite \
  -type TrueColor "BMP3:$nsis/nsis-entete.bmp"
rsvg-convert --width 112 --height 112 "$logo/tresse-symbole-sombre.svg" >"$travail/cote.png"
magick -size 164x314 xc:'#222831' "$travail/cote.png" -gravity north -geometry +0+48 -composite \
  -type TrueColor "BMP3:$nsis/nsis-cote.bmp"
echo "[+] images de l'installateur écrites dans $nsis"
