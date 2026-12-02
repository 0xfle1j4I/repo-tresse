#!/usr/bin/env bash
# Campagne de fuzzing (T8.1, docs/03-methodologie.md 9.4) : chaque cible tourne DUREE secondes, en
# parallèle et en priorité basse, puis son corpus est réduit (cmin). Avant une version candidate :
# 8 heures par cible (valeur par défaut). Journaux dans fuzz/journaux/ (non commités) ; un plantage
# laisse son entrée dans fuzz/artifacts/<cible>/ et fait échouer le script.
#
# Usage : fuzz/campagne.sh [duree_en_secondes] [cible...]
# Prérequis : chaîne nightly et cargo-fuzz (docs/versions.md).
set -euo pipefail
cd "$(dirname "$0")"

DUREE="${1:-28800}"
if [ "$#" -gt 0 ]; then shift; fi
CIBLES=("$@")
if [ "${#CIBLES[@]}" -eq 0 ]; then
  CIBLES=(content_disposition file_name native_message_frame ipc_frame ipc_json
    ytdlp_progress ytdlp_info checksums_file settings_import)
fi
case "$DUREE" in
'' | *[!0-9]*)
  echo "[x] durée invalide : $DUREE (secondes attendues)" >&2
  exit 2
  ;;
esac

mkdir -p journaux
echo "[*] construction des cibles"
cargo +nightly fuzz build >journaux/construction.log 2>&1

declare -A pids
for cible in "${CIBLES[@]}"; do
  echo "[*] $cible : $DUREE s"
  nice -n 19 cargo +nightly fuzz run "$cible" -- \
    -max_total_time="$DUREE" -rss_limit_mb=1024 -print_final_stats=1 \
    >"journaux/$cible.log" 2>&1 &
  pids[$cible]=$!
done

echec=0
for cible in "${CIBLES[@]}"; do
  if wait "${pids[$cible]}"; then
    executions=$(grep -o 'Done [0-9]* runs' "journaux/$cible.log" | tail -1 || true)
    echo "[+] $cible : ${executions:-terminé}, aucun plantage"
  else
    echec=1
    echo "[x] $cible : plantage ou arrêt, voir fuzz/journaux/$cible.log et fuzz/artifacts/$cible/"
  fi
done

for cible in "${CIBLES[@]}"; do
  avant=$(find "corpus/$cible" -type f | wc -l)
  nice -n 19 cargo +nightly fuzz cmin "$cible" >>"journaux/$cible.log" 2>&1 || true
  apres=$(find "corpus/$cible" -type f | wc -l)
  echo "[*] $cible : corpus réduit de $avant à $apres fichiers"
done
exit "$echec"
