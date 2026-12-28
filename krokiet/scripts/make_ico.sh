#!/usr/bin/env bash
# Draws the application icon of the Windows executable (assets/krokiet.ico) from the SVG of the desktop entry.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
svg="$root/../data/icons/io.github.qarmin.krokiet.svg"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
sizes=(16 24 32 48 64 128 256)
for size in "${sizes[@]}"; do
    magick -background none -density 1200 "$svg" -resize "${size}x${size}" -gravity center -extent "${size}x${size}" "PNG32:$tmp/$size.png"
done
files=(); for size in "${sizes[@]}"; do files+=("$tmp/$size.png"); done
magick "${files[@]}" "$root/assets/krokiet.ico"
