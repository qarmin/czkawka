#!/usr/bin/env bash
# Pictures of the mock for release notes, packed with the features of the latest version: bash release_shots.sh [output directory] [dark|light]
# Defaults to tmp/release/krokiet_zelazo/<theme>. Needs the binary (cargo build) and nothing else.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
THEME=${2:-dark}
OUT=$(realpath -m "${1:-tmp/release/krokiet_zelazo/$THEME}")
BIN=${BIN:-target/debug/krokiet_zelazo}
SIZE=${SIZE:-1600x900}
[ -x "$BIN" ] || { echo "no binary at $BIN, build it first (cargo build)" >&2; exit 1; }
LIGHT=()
[ "$THEME" = light ] && LIGHT=(--light)
mkdir -p "$OUT"
# name:state pairs, in the order of the release notes
SHOTS=(
    "01_duplicates:checked"
    "02_scan_scope:scope_overridden"
    "03_scope_set_name:folder_set_name"
    "04_search_settings:settings_changed"
    "05_select_popup:select_popup"
    "06_disk_usage:disk_realistic"
    "07_disk_rings:disk_realistic_rings"
    "08_compare_images:compare"
    "09_context_menu:context_menu"
    "10_tool_settings:tool_settings"
    "11_file_search:file_search_realistic"
)
for pair in "${SHOTS[@]}"; do
    name=${pair%%:*}
    state=${pair##*:}
    "$BIN" --mock --png "$OUT/$name.png" --state "$state" --window "$SIZE" "${LIGHT[@]}" >/dev/null
done
echo "wrote ${#SHOTS[@]} pictures to $OUT"
