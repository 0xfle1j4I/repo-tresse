#!/bin/sh
# Installe ou met à jour Tresse sous Linux :
#
#   curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh
#
# Options, après "| sh -s --" :
#   --test          version de test si elle est plus récente (nouveautés en avance)
#   --archive       archive dans ~/.local, sans droits administrateur, quelle que soit la distribution
#   --desinstaller  retire Tresse (réglages et téléchargements conservés)
#   --aide          affiche cette aide
#
# Debian, Ubuntu, Linux Mint : paquet .deb (apt). Fedora : paquet .rpm (dnf). Autres distributions
# (Arch, Omarchy, Manjaro, openSUSE...) : archive installée dans ~/.local. Le fichier téléchargé est
# comparé au SHA256SUMS de sa version avant toute installation. Relancer la même commande met à jour ;
# réglages, liste et fichiers téléchargés ne sont jamais touchés. Jamais de retour à une version plus
# ancienne (elle ne relirait pas une base plus récente) : une version de test installée reste jusqu'à
# la stable suivante. PC 64 bits (x86_64) seulement ; ailleurs, compiler depuis les sources (README).
#
# Tout le travail est dans des fonctions appelées à la dernière ligne : un script reçu à moitié
# (connexion coupée) ne fait rien.
set -eu

DEPOT=0xfle1j4I/repo-tresse
NOM=tresse-desktop
# L'application cherche son extension dans <préfixe>/share/tresse-desktop, à côté de <préfixe>/bin.
PREFIXE="$HOME/.local"
# Menu des applications et icônes.
DONNEES="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"

info() { printf '[*] %s\n' "$*"; }
ok() { printf '[+] %s\n' "$*"; }
alerte() { printf '[!] %s\n' "$*" >&2; }
echec() {
  printf '[x] %s\n' "$*" >&2
  exit 1
}

aide() {
  cat <<'FIN'
Tresse : installation et mise à jour sous Linux.

  curl -fsSL https://raw.githubusercontent.com/0xfle1j4I/repo-tresse/main/install.sh | sh
  ... | sh -s -- --test          version de test si elle est plus récente
  ... | sh -s -- --archive       archive dans ~/.local, sans droits administrateur
  ... | sh -s -- --desinstaller  retire Tresse (réglages et téléchargements conservés)

Debian, Ubuntu, Mint : paquet .deb ; Fedora : paquet .rpm ; autres : archive dans ~/.local.
FIN
}

# Téléchargement en HTTPS uniquement (redirections comprises), quelques nouvelles tentatives.
recuperer() { # $1 adresse, $2 fichier
  curl -fsSL --proto '=https' --tlsv1.2 --retry 3 --connect-timeout 20 -o "$2" -- "$1"
}

# Commande d'administration : sudo seulement pour un utilisateur ordinaire. apt-get attend (10 min
# au plus) le verrou de dpkg, pris par les mises à jour automatiques juste après le démarrage.
admin() {
  if [ "$1" = apt-get ]; then
    shift
    set -- apt-get -o DPkg::Lock::Timeout=600 "$@"
  fi
  if [ "$(id -u)" -ne 0 ]; then
    command -v sudo >/dev/null 2>&1 || echec "sudo introuvable : relancez avec --archive (installation dans ~/.local)."
    sudo "$@" </dev/null
  else
    "$@" </dev/null
  fi
}

etiquette_valide() {
  printf '%s\n' "$1" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-beta\.[1-9][0-9]*)?$'
}

# Clé de tri d'une version (vX.Y.Z ou X.Y.Z-beta.N, déjà validée) : X.Y.Z-beta.N avant X.Y.Z.
CLE='function cle(v,  p, c) {
  sub(/^v/, "", v); c = 99999
  if (sub(/-beta\./, " ", v)) { split(v, p, " "); v = p[1]; c = p[2] }
  split(v, p, "."); return sprintf("%09d%09d%09d%05d", p[1], p[2], p[3], c)
}'

plus_recente() { # $1 plus récente que $2 ?
  awk -v a="$1" -v b="$2" "$CLE"' BEGIN { exit !(cle(a) > cle(b)) }'
}

# Version à installer : la dernière stable ("Latest" de GitHub), ou avec --test la publication la
# plus récente, version de test comprise.
choisir_version() {
  if [ "$CANAL" = stable ]; then
    adresse="$(curl -fsSIL --proto '=https' --tlsv1.2 --retry 3 -o /dev/null -w '%{url_effective}' \
      -- "https://github.com/$DEPOT/releases/latest")" ||
      echec "GitHub ne répond pas : vérifiez la connexion, puis relancez la commande."
    ETIQUETTE="${adresse##*/}"
  else
    recuperer "https://api.github.com/repos/$DEPOT/releases?per_page=30" "$TEMP/versions.json" ||
      echec "GitHub ne répond pas : vérifiez la connexion, puis relancez la commande."
    # La plus haute des versions publiées (et non la dernière par date : un correctif de la stable
    # peut suivre une version de test).
    ETIQUETTE="$(sed -n 's/^ *"tag_name": *"\([^"]*\)".*/\1/p' "$TEMP/versions.json" |
      grep -E '^v[0-9]+\.[0-9]+\.[0-9]+(-beta\.[1-9][0-9]*)?$' |
      awk "$CLE"' { k = cle($0); if (k > m) { m = k; t = $0 } } END { print t }' || true)"
  fi
  if ! etiquette_valide "$ETIQUETTE"; then
    # Sans version stable, GitHub renvoie /releases/latest vers la liste des versions.
    [ "$CANAL" = test ] ||
      echec "Aucune version stable publiée pour l'instant ; la version de test s'installe avec --test (voir --aide)."
    echec "Aucune version publiée de Tresse trouvée."
  fi
  VERSION="${ETIQUETTE#v}"
}

# Paquet de la distribution si apt ou dnf est là ; sinon archive dans ~/.local.
choisir_format() {
  if [ "$ARCHIVE" = oui ]; then
    FORMAT=archive
  elif command -v apt-get >/dev/null 2>&1 && command -v dpkg >/dev/null 2>&1; then
    FORMAT=deb
  elif command -v dnf >/dev/null 2>&1 && command -v rpm >/dev/null 2>&1; then
    FORMAT=rpm
  else
    FORMAT=archive
  fi
  case "$FORMAT" in
  deb) MOTIF='_amd64\.deb$' ;;
  rpm) MOTIF='\.x86_64\.rpm$' ;;
  archive) MOTIF='-linux-x86_64\.tar\.gz$' ;;
  esac
}

# Version déjà installée sous la même forme (paquet, ou fichier "version" de l'archive) ; vide si
# aucune ou illisible (installation depuis les sources : remplacée).
version_installee() {
  INSTALLEE=""
  case "$FORMAT" in
  deb)
    INSTALLEE="$(dpkg-query -W -f='${db:Status-Abbrev}${Version}' tresse 2>/dev/null || true)"
    case "$INSTALLEE" in
    "ii "*) INSTALLEE="${INSTALLEE#ii }" ;;
    *) INSTALLEE="" ;;
    esac
    ;;
  rpm) INSTALLEE="$(rpm -q --qf '%{VERSION}' tresse 2>/dev/null || true)" ;;
  archive)
    if [ -r "$PREFIXE/share/$NOM/version" ]; then
      INSTALLEE="$(head -n 1 "$PREFIXE/share/$NOM/version")"
    fi
    ;;
  esac
  # Paquets : X.Y.Z~beta.N.
  INSTALLEE="$(printf '%s' "$INSTALLEE" | tr '~' '-')"
  etiquette_valide "v$INSTALLEE" || INSTALLEE=""
}

# Télécharge SHA256SUMS puis le fichier de la version qui correspond au format, et compare
# l'empreinte. Le nom vient de SHA256SUMS : lettres, chiffres, point, tiret, soulignement seulement.
telecharger() {
  base="https://github.com/$DEPOT/releases/download/$ETIQUETTE"
  recuperer "$base/SHA256SUMS" "$TEMP/SHA256SUMS" ||
    echec "Liste des empreintes introuvable pour Tresse $VERSION."
  FICHIER="$(awk 'NF == 2 { n = $2; sub(/^\*/, "", n); print n }' "$TEMP/SHA256SUMS" |
    grep -E -e "$MOTIF" | grep -E '^[A-Za-z0-9._-]+$' || true)"
  [ -n "$FICHIER" ] || echec "Tresse $VERSION n'a pas de fichier pour ce système ($FORMAT)."
  [ "$(printf '%s\n' "$FICHIER" | wc -l)" -eq 1 ] || echec "Plusieurs fichiers possibles pour Tresse $VERSION ($FORMAT)."
  info "Téléchargement de $FICHIER..."
  recuperer "$base/$FICHIER" "$TEMP/$FICHIER" || echec "Téléchargement de $FICHIER interrompu : relancez la commande."
  awk -v n="$FICHIER" 'NF == 2 && ($2 == n || $2 == "*" n)' "$TEMP/SHA256SUMS" >"$TEMP/attendu"
  (cd "$TEMP" && sha256sum -c attendu >/dev/null 2>&1) ||
    echec "Empreinte de $FICHIER différente de SHA256SUMS : rien n'a été installé."
  ok "Empreinte SHA-256 vérifiée."
}

installer_deb() {
  info "Installation du paquet (apt ; le mot de passe administrateur peut être demandé)..."
  # Lisible par l'utilisateur _apt d'apt (sinon avertissement "unsandboxed").
  chmod 755 "$TEMP" && chmod 644 "$TEMP/$FICHIER"
  admin apt-get install -y "$TEMP/$FICHIER"
}

installer_rpm() {
  info "Installation du paquet (dnf ; le mot de passe administrateur peut être demandé)..."
  admin dnf install -y "$TEMP/$FICHIER"
}

# Bibliothèques de l'archive absentes du système : commande de la distribution, ou liste.
bibliotheques() {
  manque="$(ldd "$1" 2>/dev/null | awk '/not found/ { print $1 }' || true)"
  if ! { ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null; } |
    grep -Eq 'lib(ayatana-)?appindicator3\.so\.1'; then
    manque="$manque libayatana-appindicator3.so.1"
  fi
  [ -n "$(printf '%s' "$manque" | tr -d ' \n')" ] || return 0
  if command -v pacman >/dev/null 2>&1; then
    commande="pacman -S --needed --noconfirm webkit2gtk-4.1 libayatana-appindicator"
  elif command -v zypper >/dev/null 2>&1; then
    commande="zypper --non-interactive install libwebkit2gtk-4_1-0 libayatana-appindicator3-1"
  elif command -v apt-get >/dev/null 2>&1; then
    commande="apt-get install -y libwebkit2gtk-4.1-0 libayatana-appindicator3-1"
  elif command -v dnf >/dev/null 2>&1; then
    commande="dnf install -y webkit2gtk4.1 libayatana-appindicator-gtk3"
  else
    # shellcheck disable=SC2086 # une bibliothèque par mot
    alerte "Bibliothèques manquantes :" $manque
    echec "Installez WebKitGTK 4.1 et libayatana-appindicator3 avec le gestionnaire de paquets, puis relancez la commande."
  fi
  info "Bibliothèques système nécessaires (WebKitGTK, zone de notification) : $commande"
  # shellcheck disable=SC2086 # commande en mots séparés, aucune donnée externe
  admin $commande || echec "Bibliothèques non installées : lancez \"sudo $commande\", puis relancez la commande."
}

installer_archive() {
  [ "$(id -u)" -ne 0 ] || echec "L'archive s'installe pour un utilisateur : relancez la commande sans sudo."
  # Exec du raccourci entre guillemets, écrit par sed : ces caractères y seraient interprétés.
  case "$PREFIXE$DONNEES" in
  *[\"\`\$\\%\|\&]*) echec "Dossier personnel non pris en charge (guillemet, \$, \\, %, | ou &) : $HOME" ;;
  esac
  tar -xzf "$TEMP/$FICHIER" -C "$TEMP" tresse
  source="$TEMP/tresse"
  [ -x "$source/bin/$NOM" ] || echec "Archive incomplète : rien n'a été installé."
  bibliotheques "$source/bin/$NOM"
  if [ -e "$PREFIXE/bin/$NOM" ]; then
    info "Installation existante : mise à jour (réglages, liste et fichiers téléchargés conservés)."
  fi
  install -Dm755 "$source/bin/$NOM" "$PREFIXE/bin/$NOM"
  install -Dm755 "$source/bin/tresse-host" "$PREFIXE/bin/tresse-host"
  rm -rf "$PREFIXE/share/$NOM/extension"
  mkdir -p "$PREFIXE/share/$NOM"
  cp -R "$source/share/$NOM/extension" "$PREFIXE/share/$NOM/extension"
  install -Dm644 "$source/share/doc/$NOM/licences-tierces.md" "$PREFIXE/share/doc/$NOM/licences-tierces.md"
  for icone in "$source"/share/icons/hicolor/*/apps/"$NOM".png; do
    taille="${icone%/apps/*}"
    taille="${taille##*/}"
    install -Dm644 "$icone" "$DONNEES/icons/hicolor/$taille/apps/$NOM.png"
  done
  mkdir -p "$DONNEES/applications"
  sed "s|^Exec=.*|Exec=\"$PREFIXE/bin/$NOM\"|" "$source/share/applications/$NOM.desktop" \
    >"$DONNEES/applications/$NOM.desktop"
  printf '%s\n' "$VERSION" >"$PREFIXE/share/$NOM/version"
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$DONNEES/applications" || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$DONNEES/icons/hicolor" || true
  fi
}

# Deux Tresse (paquet dans /usr et copie dans ~/.local) : deux entrées dans le menu, car les
# paquets .deb et .rpm de Tauri nomment leur raccourci Tresse.desktop (ici tresse-desktop.desktop).
signaler_doublon() {
  if [ "$FORMAT" = archive ] && [ -e "/usr/bin/$NOM" ]; then
    alerte "Tresse est aussi installé en paquet (/usr/bin/$NOM) : le menu des applications en montrera deux."
    alerte "Pour ne garder que cette copie, retirez le paquet \"tresse\" avec le gestionnaire de paquets."
  elif [ "$FORMAT" != archive ] && [ -e "$PREFIXE/bin/$NOM" ]; then
    alerte "Une autre copie de Tresse est dans $PREFIXE/bin : le menu des applications en montrera deux."
    alerte "Pour ne garder que le paquet : supprimez $PREFIXE/bin/$NOM et $DONNEES/applications/$NOM.desktop."
  fi
}

ouvert() {
  command -v pgrep >/dev/null 2>&1 && pgrep -u "$(id -u)" -x "$NOM" >/dev/null 2>&1
}

desinstaller() {
  # Paquet système (.deb, .rpm, ou PKGBUILD d'Arch).
  if [ -e "/usr/bin/$NOM" ]; then
    if command -v dpkg >/dev/null 2>&1 && paquet="$(dpkg -S "/usr/bin/$NOM" 2>/dev/null | cut -d: -f1)" && [ -n "$paquet" ]; then
      info "Retrait du paquet $paquet (apt)..."
      admin apt-get remove -y "$paquet"
    elif command -v rpm >/dev/null 2>&1 && paquet="$(rpm -qf --qf '%{NAME}' "/usr/bin/$NOM" 2>/dev/null)"; then
      info "Retrait du paquet $paquet (dnf)..."
      admin dnf remove -y "$paquet"
    elif command -v pacman >/dev/null 2>&1 && paquet="$(pacman -Qqo "/usr/bin/$NOM" 2>/dev/null)"; then
      info "Retrait du paquet $paquet (pacman)..."
      admin pacman -R --noconfirm "$paquet"
    else
      alerte "/usr/bin/$NOM n'appartient à aucun paquet connu : supprimez-le à la main."
    fi
  fi
  # Copie dans ~/.local (archive, ou installation depuis les sources).
  rm -f "$PREFIXE/bin/$NOM" "$PREFIXE/bin/tresse-host" "$DONNEES/applications/$NOM.desktop"
  rm -rf "$PREFIXE/share/$NOM/extension" "$PREFIXE/share/doc/$NOM"
  rm -f "$PREFIXE/share/$NOM/version"
  rmdir "$PREFIXE/share/$NOM" 2>/dev/null || true
  for icone in "$DONNEES"/icons/hicolor/*/apps/"$NOM".png; do
    rm -f "$icone"
  done
  # Déclarations de l'hôte auprès des navigateurs et démarrage avec la session, écrits par
  # l'application elle-même.
  for navigateur in google-chrome google-chrome-beta google-chrome-unstable chromium \
    BraveSoftware/Brave-Browser microsoft-edge microsoft-edge-beta vivaldi; do
    rm -f "$CONFIG/$navigateur/NativeMessagingHosts/app.tresse.hote.json"
  done
  rm -f "$HOME/.librewolf/native-messaging-hosts/app.tresse.hote.json" \
    "$HOME/.mozilla/native-messaging-hosts/app.tresse.hote.json" "$CONFIG/autostart/tresse.desktop"
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$DONNEES/applications" || true
  fi
  ok "Tresse est retiré. Vos téléchargements et réglages ne sont pas touchés."
  if ouvert; then
    alerte "Tresse est encore ouvert : quittez-le (zone de notification > Quitter Tresse)."
  fi
}

principal() {
  CANAL=stable
  ARCHIVE=non
  MODE=installer
  for argument in "$@"; do
    case "$argument" in
    --test) CANAL="test" ;;
    --archive) ARCHIVE=oui ;;
    --desinstaller) MODE=desinstaller ;;
    -h | --aide | --help)
      aide
      return 0
      ;;
    *) echec "Option inconnue : $argument (voir --aide)." ;;
    esac
  done

  [ "$(uname -s)" = Linux ] || echec "Ce script est pour Linux. Windows : voir le README (install.ps1)."
  if [ "$MODE" = desinstaller ]; then
    desinstaller
    return 0
  fi

  case "$(uname -m)" in
  x86_64 | amd64) ;;
  *) echec "Pas de version publiée pour ce processeur ($(uname -m)) : compilez Tresse depuis les sources (README)." ;;
  esac
  for outil in curl sha256sum tar awk sed grep; do
    command -v "$outil" >/dev/null 2>&1 || echec "Commande introuvable : $outil (à installer d'abord)."
  done

  TEMP="$(mktemp -d)"
  trap 'rm -rf "$TEMP"' EXIT
  trap 'exit 130' INT TERM

  choisir_version
  choisir_format
  version_installee
  if [ "$INSTALLEE" = "$VERSION" ]; then
    ok "Tresse $VERSION est déjà installé : rien à mettre à jour."
    return 0
  fi
  if [ -n "$INSTALLEE" ] && plus_recente "$INSTALLEE" "$VERSION"; then
    ok "Tresse $INSTALLEE est installé, plus récent que $VERSION : rien à faire."
    info "Une version plus ancienne ne relirait pas sa base : celle-ci reste jusqu'à la suivante."
    return 0
  fi
  case "$VERSION" in
  *-*) info "Tresse $VERSION (version de test)${INSTALLEE:+, remplace $INSTALLEE}." ;;
  *) info "Tresse $VERSION${INSTALLEE:+, remplace $INSTALLEE}." ;;
  esac
  telecharger
  case "$FORMAT" in
  deb) installer_deb ;;
  rpm) installer_rpm ;;
  archive) installer_archive ;;
  esac

  ok "Tresse $VERSION est installé : menu des applications > Tresse."
  if [ "$FORMAT" = archive ]; then
    case ":$PATH:" in
    *":$PREFIXE/bin:"*) ok "En terminal : $NOM" ;;
    *) info "Pour le lancer depuis un terminal, ajoutez $PREFIXE/bin à PATH (le menu fonctionne déjà)." ;;
    esac
  fi
  if ouvert; then
    info "Tresse est ouvert : quittez-le (zone de notification > Quitter Tresse) et relancez-le pour passer à cette version."
  fi
  info "Mettre à jour : relancez la même commande. Retirer : ... | sh -s -- --desinstaller"
  signaler_doublon
}

principal "$@"
