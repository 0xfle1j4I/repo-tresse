#!/usr/bin/env bash
# Icônes de l'application (T9.2) depuis docs/identite/logo/tresse-icone-app.svg :
# PNG de 16 à 512 px (raccourcis Linux, thème hicolor) et ICO de 16 à 256 px (Windows).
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
rendre() { rsvg-convert --width "$1" --height "$1" "$source" | magick png:- "PNG32:$2"; }

for taille in 16 32 48 64 128; do
  rendre "$taille" "$sortie/${taille}x${taille}.png"
done
rendre 256 "$sortie/128x128@2x.png"
rendre 512 "$sortie/icon.png"

travail=$(mktemp -d)
trap 'rm -rf "$travail"' EXIT

ico=()
for taille in 16 24 32 48 64 128 256; do
  rendre "$taille" "$travail/$taille.png"
  ico+=("$travail/$taille.png")
done
magick "${ico[@]}" "$sortie/icon.ico"
echo "[+] icônes écrites dans $sortie"
