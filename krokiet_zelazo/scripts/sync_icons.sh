#!/usr/bin/env bash
# Copies the SVG icons of Krokiet into widgets/assets/icons without the krokiet_ prefix.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
for file in "$root"/../krokiet/icons/krokiet_*.svg; do
    name=$(basename "$file" .svg)
    cp "$file" "$root/widgets/assets/icons/${name#krokiet_}.svg"
done
