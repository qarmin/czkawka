#!/usr/bin/env bash
# Four portrait pictures of the mock (the newest features) in one 1920x1080 picture for release notes:
# bash release_shots.sh [output directory] [dark|light]; writes <dir>/cedinia_release.png and the four parts.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
THEME=${2:-dark}
OUT=$(realpath -m "${1:-$ROOT/tmp/release/cedinia/$THEME}")
BIN=${BIN:-$ROOT/../target/debug/cedinia}
[ -x "$BIN" ] || { echo "no binary at $BIN, build it first (cargo build -p cedinia)" >&2; exit 1; }
command -v convert >/dev/null || { echo "ImageMagick (convert) is needed" >&2; exit 1; }
CANVAS_WIDTH=1920
CANVAS_HEIGHT=1080
PHONE_HEIGHT=900
GAP=36
LIGHT=()
BACKGROUND='#0d0d0f'
if [ "$THEME" = light ]; then
    LIGHT=(--light)
    BACKGROUND='#e8e8ec'
fi
mkdir -p "$OUT"
shot() { "$BIN" --png "$OUT/$1.png" "${LIGHT[@]}" "${@:2}" >/dev/null; }
shot 1_duplicates --screen selected --tool 0
shot 2_disk_usage --screen folder --tool 12
shot 3_compare --screen compare_split --tool 2
shot 4_file_search --screen tool --tool 13
convert -size "${CANVAS_WIDTH}x${CANVAS_HEIGHT}" "xc:$BACKGROUND" \
    \( "$OUT/1_duplicates.png" "$OUT/2_disk_usage.png" "$OUT/3_compare.png" "$OUT/4_file_search.png" \
    -resize "x$PHONE_HEIGHT" -background "$BACKGROUND" -splice "${GAP}x0" +append -chop "${GAP}x0" \) \
    -gravity center -composite "$OUT/cedinia_release.png"
echo "wrote $OUT/cedinia_release.png"
