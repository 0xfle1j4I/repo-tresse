#!/usr/bin/env bash
# Archive Linux générique de Tresse (Arch, Omarchy, Manjaro, openSUSE... : toute distribution sans
# apt ni dnf), installée par install.sh dans ~/.local, sans droits administrateur.
#
#   packaging/linux/archive.sh <dossier de sortie>
#
# Prend le programme déjà construit (target/release : tresse-desktop, tresse-host) et l'extension
# (extension/dist, dist-firefox, tresse-firefox.xpi) ; écrit Tresse-<version>-linux-x86_64.tar.gz.
# Contenu, à la manière de ~/.local (l'application cherche son extension dans
# <préfixe>/share/tresse-desktop/extension, à côté de <préfixe>/bin) :
#   tresse/bin/tresse-desktop, tresse/bin/tresse-host
#   tresse/share/applications/tresse-desktop.desktop   (Exec réécrit par install.sh)
#   tresse/share/icons/hicolor/<taille>/apps/tresse-desktop.png
#   tresse/share/tresse-desktop/extension/{chromium,firefox,tresse-firefox.xpi}
#   tresse/share/doc/tresse-desktop/licences-tierces.md
# Bibliothèques nécessaires (non incluses) : WebKitGTK 4.1, GTK 3, libayatana-appindicator3.
set -euo pipefail

RACINE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APP="$RACINE/apps/tresse-desktop/src-tauri"
NOM=tresse-desktop

[ $# -eq 1 ] || { printf '[x] Usage : %s <dossier de sortie>\n' "$0" >&2; exit 1; }
SORTIE="$(mkdir -p "$1" && cd "$1" && pwd)"
VERSION="$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$APP/tauri.conf.json" | head -n 1)"
[ -n "$VERSION" ] || { printf '[x] Version introuvable dans tauri.conf.json\n' >&2; exit 1; }
CIBLE="${CARGO_TARGET_DIR:-$RACINE/target}/release"
for fichier in "$CIBLE/$NOM" "$CIBLE/tresse-host" "$RACINE/extension/dist/manifest.json" \
  "$RACINE/extension/dist-firefox/manifest.json" "$RACINE/extension/tresse-firefox.xpi"; do
  [ -e "$fichier" ] || { printf '[x] Introuvable (construire d'"'"'abord) : %s\n' "$fichier" >&2; exit 1; }
done

TEMP="$(mktemp -d)"
trap 'rm -rf "$TEMP"' EXIT
DEST="$TEMP/tresse"
PARTAGE="$DEST/share"

install -Dm755 "$CIBLE/$NOM" "$DEST/bin/$NOM"
install -Dm755 "$CIBLE/tresse-host" "$DEST/bin/tresse-host"
for taille in 16x16 32x32 48x48 64x64 128x128 256x256 512x512; do
  case "$taille" in
  256x256) source="$APP/icons/128x128@2x.png" ;;
  512x512) source="$APP/icons/icon.png" ;;
  *) source="$APP/icons/$taille.png" ;;
  esac
  install -Dm644 "$source" "$PARTAGE/icons/hicolor/$taille/apps/$NOM.png"
done
# Même modèle que les paquets .deb et .rpm ; install.sh remplace Exec par le chemin installé.
mkdir -p "$PARTAGE/applications"
sed -e "s/{{name}}/Tresse/" -e "s/{{icon}}/$NOM/" -e "s/{{exec}}/$NOM/g" \
  -e "s/{{comment}}/Gestionnaire de téléchargements multi-connexions/" \
  "$APP/linux/tresse.desktop" >"$PARTAGE/applications/$NOM.desktop"
if grep -q '{{' "$PARTAGE/applications/$NOM.desktop"; then
  printf '[x] Variable du raccourci non remplacée (linux/tresse.desktop)\n' >&2
  exit 1
fi
mkdir -p "$PARTAGE/$NOM/extension"
cp -R "$RACINE/extension/dist" "$PARTAGE/$NOM/extension/chromium"
cp -R "$RACINE/extension/dist-firefox" "$PARTAGE/$NOM/extension/firefox"
install -Dm644 "$RACINE/extension/tresse-firefox.xpi" "$PARTAGE/$NOM/extension/tresse-firefox.xpi"
install -Dm644 "$RACINE/docs/licences-tierces.md" "$PARTAGE/doc/$NOM/licences-tierces.md"

ARCHIVE="$SORTIE/Tresse-$VERSION-linux-x86_64.tar.gz"
# Propriétaire neutre et ordre stable : deux constructions du même programme donnent la même liste.
tar -C "$TEMP" --sort=name --owner=0 --group=0 --numeric-owner -czf "$ARCHIVE" tresse
printf '[+] %s (%s)\n' "$ARCHIVE" "$(du -h "$ARCHIVE" | cut -f1)"
