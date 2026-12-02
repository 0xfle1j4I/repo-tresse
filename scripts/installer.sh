#!/usr/bin/env bash
# Installe Tresse depuis les sources pour l'utilisateur courant (Linux), sans droits administrateur.
#
#   ./scripts/installer.sh                 vérifie, construit et installe Tresse (menu des applications)
#   ./scripts/installer.sh --dev           prépare seulement l'environnement de développement
#   ./scripts/installer.sh --verifier      vérifie les prérequis sans rien modifier
#   ./scripts/installer.sh --desinstaller  retire Tresse (réglages et téléchargements conservés)
#   ./scripts/installer.sh --oui           accepte d'avance l'installation des bibliothèques système
#
# Installé dans ~/.local/bin (programme) et ~/.local/share (raccourci, icônes). Seules les
# bibliothèques système manquantes demandent sudo, après confirmation. Les paquets tout faits
# (.deb, .rpm, installateur Windows) sont décrits dans docs/installation.md.
set -euo pipefail

RACINE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$RACINE/apps/tresse-desktop"
UI="$APP/ui"
ICONES="$APP/src-tauri/icons"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
NOM=tresse-desktop
NODE_MIN=22.17.0 # "engines" de apps/tresse-desktop/ui/package.json

info() { printf '[*] %s\n' "$*"; }
ok() { printf '[+] %s\n' "$*"; }
alerte() { printf '[!] %s\n' "$*" >&2; }
echec() {
  printf '[x] %s\n' "$*" >&2
  exit 1
}

usage() { sed -n '2,13s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; }

MODE=installer
OUI=non
for argument in "$@"; do
  case "$argument" in
  --dev) MODE=dev ;;
  --verifier) MODE=verifier ;;
  --desinstaller) MODE=desinstaller ;;
  --oui) OUI=oui ;;
  -h | --aide | --help)
    usage
    exit 0
    ;;
  *) echec "Option inconnue : $argument (voir --aide)." ;;
  esac
done

# Famille de distribution, lue sans exécuter /etc/os-release.
famille() {
  local champs=""
  if [ -r /etc/os-release ]; then
    champs=" $(grep -E '^(ID|ID_LIKE)=' /etc/os-release | cut -d= -f2- | tr -d '"' | tr '\n' ' ') "
  fi
  case "$champs" in
  *" arch "*) echo arch ;;
  *" debian "* | *" ubuntu "*) echo debian ;;
  *" fedora "* | *" rhel "*) echo fedora ;;
  *) echo autre ;;
  esac
}

# Commande qui installe les bibliothèques de compilation de Tauri (WebKitGTK, GTK, zone de
# notification), d'après https://v2.tauri.app/start/prerequisites/ (vérifié le 2026-11-30).
COMMANDE=()
commande_paquets() {
  case "$1" in
  arch) COMMANDE=(sudo pacman -S --needed base-devel webkit2gtk-4.1 libayatana-appindicator librsvg) ;;
  debian) COMMANDE=(sudo apt-get install -y build-essential pkg-config libwebkit2gtk-4.1-dev
    libayatana-appindicator3-dev librsvg2-dev) ;;
  fedora) COMMANDE=(sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config webkit2gtk4.1-devel
    libappindicator-gtk3-devel librsvg2-devel) ;;
  *) COMMANDE=() ;;
  esac
}

version_suffisante() { # $1 >= $2 ?
  [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n 1)" = "$2" ]
}

MANQUE_SYSTEME=non
MANQUE_OUTILS=non

verifier_systeme() {
  local manquant=()
  command -v cc >/dev/null 2>&1 || manquant+=("compilateur C (cc)")
  if ! command -v pkg-config >/dev/null 2>&1; then
    manquant+=("pkg-config")
  else
    local module
    for module in webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0 gtk+-3.0; do
      pkg-config --exists "$module" || manquant+=("$module")
    done
  fi
  # Chargée à l'exécution (dlopen) : sans elle, Tresse ne démarre pas.
  # Sortie lue en entier : avec pipefail, `grep -q` qui s'arrête tôt ferait échouer ldconfig (SIGPIPE).
  if ! ldconfig -p 2>/dev/null | grep -E 'lib(ayatana-)?appindicator3\.so\.1' >/dev/null; then
    manquant+=("libayatana-appindicator (zone de notification)")
  fi
  if [ ${#manquant[@]} -eq 0 ]; then
    ok "Bibliothèques système présentes."
  else
    MANQUE_SYSTEME=oui
    alerte "Bibliothèques système manquantes : ${manquant[*]}."
  fi
}

verifier_outils() {
  if command -v rustup >/dev/null 2>&1; then
    ok "rustup présent (Rust épinglé par rust-toolchain.toml, installé au premier usage)."
  elif command -v cargo >/dev/null 2>&1; then
    alerte "cargo est là mais pas rustup : la version de Rust du projet (rust-toolchain.toml) ne sera pas installée."
    alerte "Installez rustup (paquet \"rustup\" de la distribution, ou https://rustup.rs)."
    MANQUE_OUTILS=oui
  else
    alerte "Rust manque : installez rustup (paquet \"rustup\" de la distribution, ou https://rustup.rs)."
    MANQUE_OUTILS=oui
  fi
  if command -v node >/dev/null 2>&1 && command -v npm >/dev/null 2>&1; then
    local version
    version="$(node -p 'process.versions.node')"
    if version_suffisante "$version" "$NODE_MIN"; then
      ok "Node.js $version présent."
    else
      alerte "Node.js $version trop ancien (il faut $NODE_MIN ou plus) : https://nodejs.org/fr/download (nvm, fnm ou mise)."
      MANQUE_OUTILS=oui
    fi
  else
    alerte "Node.js manque ($NODE_MIN ou plus) : https://nodejs.org/fr/download (nvm, fnm ou mise)."
    MANQUE_OUTILS=oui
  fi
}

proposer_paquets() {
  local reponse
  commande_paquets "$(famille)"
  if [ ${#COMMANDE[@]} -eq 0 ]; then
    echec "Distribution non reconnue : installez les paquets listés sur https://v2.tauri.app/start/prerequisites/ puis relancez."
  fi
  info "Commande proposée : ${COMMANDE[*]}"
  if [ "$OUI" = oui ]; then
    reponse=o
  elif [ -t 0 ]; then
    read -r -p "[?] La lancer maintenant (sudo demandera votre mot de passe) ? [o/N] " reponse
  else
    echec "Pas de terminal pour confirmer : lancez la commande ci-dessus, puis relancez ce script."
  fi
  case "$reponse" in
  o | O | oui | y | yes) "${COMMANDE[@]}" ;;
  *) echec "Bibliothèques non installées : lancez la commande ci-dessus, puis relancez ce script." ;;
  esac
}

preparer() {
  info "Rust du projet (rust-toolchain.toml)..."
  (
    cd "$RACINE" || exit 1
    rustup toolchain install >/dev/null 2>&1 || rustup show active-toolchain >/dev/null
  )
  (cd "$RACINE" && cargo --version)
  info "Dépendances de l'interface (package-lock.json, sans scripts d'installation)..."
  (cd "$UI" && npm ci --ignore-scripts --no-audit --no-fund)
  info "Dépendances de l'extension du navigateur..."
  (cd "$RACINE/extension" && npm ci --ignore-scripts --no-audit --no-fund)
}

dossier_cible() {
  (cd "$RACINE" && cargo metadata --format-version 1 --no-deps) |
    sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p'
}

# Raccourci du menu : même modèle que les paquets .deb et .rpm (src-tauri/linux/tresse.desktop).
ecrire_raccourci() {
  local ligne
  mkdir -p "$DATA_DIR/applications"
  while IFS= read -r ligne || [ -n "$ligne" ]; do
    case "$ligne" in
    "Exec={{exec}}") ligne="Exec=\"$BIN_DIR/$NOM\"" ;;
    *)
      ligne="${ligne//\{\{exec\}\}/$NOM}"
      ligne="${ligne//\{\{name\}\}/Tresse}"
      ligne="${ligne//\{\{icon\}\}/$NOM}"
      ligne="${ligne//\{\{comment\}\}/Gestionnaire de téléchargements multi-connexions}"
      ;;
    esac
    printf '%s\n' "$ligne"
  done <"$APP/src-tauri/linux/tresse.desktop" >"$DATA_DIR/applications/$NOM.desktop"
}

installer() {
  local cible binaire taille source
  # Exec du raccourci entre guillemets : ces caractères y seraient interprétés.
  case "$BIN_DIR" in
  *[\"\`\$\\%]*) echec "Dossier d'installation non pris en charge (guillemet, \$, \\, % ou \`) : $BIN_DIR" ;;
  esac
  info "Construction de Tresse (mode release, quelques minutes la première fois)..."
  (cd "$UI" && npm run tauri -- build --ci --no-bundle)
  cible="$(dossier_cible)"
  binaire="$cible/release/$NOM"
  [ -x "$binaire" ] || echec "Programme introuvable après la construction : $binaire"
  [ -x "$cible/release/tresse-host" ] || echec "Hôte du navigateur introuvable : $cible/release/tresse-host"

  install -Dm755 "$binaire" "$BIN_DIR/$NOM"
  # Hôte de messagerie native, à côté de l'application qui le déclare aux navigateurs.
  install -Dm755 "$cible/release/tresse-host" "$BIN_DIR/tresse-host"
  for taille in 16x16 32x32 48x48 64x64 128x128 256x256 512x512; do
    case "$taille" in
    16x16 | 32x32 | 48x48 | 64x64 | 128x128) source="$ICONES/$taille.png" ;;
    256x256) source="$ICONES/128x128@2x.png" ;;
    512x512) source="$ICONES/icon.png" ;;
    esac
    install -Dm644 "$source" "$DATA_DIR/icons/hicolor/$taille/apps/$NOM.png"
  done
  # Extension du navigateur, que Réglages > Navigateur montre à charger (Chromium, Firefox, LibreWolf).
  info "Construction de l'extension du navigateur..."
  (cd "$RACINE/extension" && npm run build >/dev/null)
  rm -rf "$DATA_DIR/tresse-desktop/extension"
  mkdir -p "$DATA_DIR/tresse-desktop/extension"
  cp -R "$RACINE/extension/dist" "$DATA_DIR/tresse-desktop/extension/chromium"
  cp -R "$RACINE/extension/dist-firefox" "$DATA_DIR/tresse-desktop/extension/firefox"
  if [ -f "$RACINE/extension/tresse-firefox.xpi" ]; then
    install -Dm644 "$RACINE/extension/tresse-firefox.xpi" "$DATA_DIR/tresse-desktop/extension/tresse-firefox.xpi"
  fi
  ecrire_raccourci
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$DATA_DIR/applications" || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" || true
  fi

  ok "Tresse est installé : menu des applications > Tresse."
  case ":$PATH:" in
  *":$BIN_DIR:"*) ok "En terminal : $NOM" ;;
  *) info "Pour le lancer depuis un terminal, ajoutez $BIN_DIR à PATH (le raccourci du menu fonctionne déjà)." ;;
  esac
  info "Pour le retirer : ./scripts/installer.sh --desinstaller"
}

desinstaller() {
  local taille navigateur config
  rm -f "$BIN_DIR/$NOM" "$BIN_DIR/tresse-host" "$DATA_DIR/applications/$NOM.desktop"
  rm -rf "$DATA_DIR/tresse-desktop/extension"
  rmdir "$DATA_DIR/tresse-desktop" 2>/dev/null || true
  # Déclarations de l'hôte auprès des navigateurs, écrites par l'application à chaque démarrage.
  config="${XDG_CONFIG_HOME:-$HOME/.config}"
  for navigateur in google-chrome google-chrome-beta google-chrome-unstable chromium \
    BraveSoftware/Brave-Browser microsoft-edge microsoft-edge-beta vivaldi; do
    rm -f "$config/$navigateur/NativeMessagingHosts/app.tresse.hote.json"
  done
  # Famille Firefox (LibreWolf, Firefox) : dossiers qu'ils lisent réellement.
  rm -f "$HOME/.librewolf/native-messaging-hosts/app.tresse.hote.json" \
    "$HOME/.mozilla/native-messaging-hosts/app.tresse.hote.json"
  # Démarrage avec le système : entrée de session écrite par l'application quand le réglage est actif.
  rm -f "$config/autostart/tresse.desktop"
  for taille in 16x16 32x32 48x48 64x64 128x128 256x256 512x512; do
    rm -f "$DATA_DIR/icons/hicolor/$taille/apps/$NOM.png"
  done
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$DATA_DIR/applications" || true
  fi
  ok "Tresse est retiré. Vos téléchargements et réglages ne sont pas touchés."
}

case "$MODE" in
desinstaller)
  desinstaller
  exit 0
  ;;
verifier)
  verifier_systeme
  verifier_outils
  if [ "$MANQUE_SYSTEME" = oui ] || [ "$MANQUE_OUTILS" = oui ]; then
    exit 1
  fi
  ok "Tout est prêt."
  exit 0
  ;;
esac

verifier_systeme
if [ "$MANQUE_SYSTEME" = oui ]; then
  proposer_paquets
  MANQUE_SYSTEME=non
  verifier_systeme
  [ "$MANQUE_SYSTEME" = non ] || echec "Il manque encore des bibliothèques (voir ci-dessus)."
fi
verifier_outils
[ "$MANQUE_OUTILS" = non ] || echec "Installez les outils indiqués ci-dessus, puis relancez ce script."
preparer
if [ "$MODE" = dev ]; then
  ok "Environnement prêt. Lancer l'application en développement :"
  info "  cd apps/tresse-desktop/ui && npm run tauri dev"
  exit 0
fi
installer
