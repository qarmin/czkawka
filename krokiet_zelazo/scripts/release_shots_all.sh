#!/usr/bin/env bash
# Every release picture of Krokiet (zelazo) and Cedinia, both themes, in one folder: bash release_shots_all.sh [output directory]
# Defaults to tmp/release/all. Needs both binaries (cargo build in krokiet_zelazo and cargo build -p cedinia in the repo root).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
REPO=$(cd "$HERE/.." && pwd)
OUT=$(realpath -m "${1:-$HERE/tmp/release/all}")
mkdir -p "$OUT"
for theme in dark light; do
    krokiet=$HERE/tmp/release/krokiet_zelazo/$theme
    cedinia=$REPO/cedinia/tmp/release/cedinia/$theme
    bash "$HERE/scripts/release_shots.sh" "$krokiet" "$theme" >/dev/null
    bash "$REPO/cedinia/scripts/release_shots.sh" "$cedinia" "$theme" >/dev/null
    for f in "$krokiet"/*.png; do
        cp "$f" "$OUT/krokiet_${theme}_$(basename "$f")"
    done
    cp "$cedinia/cedinia_release.png" "$OUT/cedinia_${theme}_release.png"
done
echo "$(find "$OUT" -name '*.png' | wc -l) pictures in $OUT"
