#!/usr/bin/env bash
# The screens of the original Krokiet (Slint) on clean settings: bash krokiet_shots.sh <output directory> [dark|light]
# Includes the widget gallery pages (screen__widget_gallery_0..5); KROKIET_SCREENSHOTS_ONLY=<name prefix> limits the screens.
# Starts krokiet on a virtual display in its screenshot mode (KROKIET_SCREENSHOTS, see krokiet/src/screenshots.rs).
set -euo pipefail

OUT=$(realpath -m "$1")
THEME=${2:-dark}
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
WORK=$ROOT/krokiet_zelazo/tmp/compare
FIXTURE=$WORK/fixture
BIN=${BIN:-$ROOT/target/debug/krokiet}
DISPLAY_NUMBER=${COMPARE_DISPLAY:-96}
export DISPLAY=:$DISPLAY_NUMBER
HOME_DIR=$WORK/krokiet_home_$THEME

for tool in Xvfb python3 convert; do
    command -v "$tool" >/dev/null || { echo "missing tool: $tool" >&2; exit 1; }
done
[ -x "$BIN" ] || { echo "no binary at $BIN, build krokiet first (cargo build -p krokiet)" >&2; exit 1; }

mkdir -p "$WORK" "$OUT"
bash "$HERE/fixture.sh" "$FIXTURE"

# Krokiet draws text with the system sans font; the port bundles Noto Sans. Giving Krokiet the same font leaves only
# the differences of the two renderers in the pictures. The SemiBold file names itself a family of its own, so a scan rule
# files it under "Noto Sans" (weight 600), which Krokiet asks for; without it Krokiet draws its bold text regular. (set NOTO_DIR to the folder with NotoSans-*.ttf).
NOTO_DIR=${NOTO_DIR:-$HOME/Projekty/Rust/zelazo/crates/zelazo-text/fonts}
if [ -f "$NOTO_DIR/NotoSans-Regular.ttf" ]; then
    mkdir -p "$WORK/fonts"
    cp "$NOTO_DIR"/NotoSans-*.ttf "$WORK/fonts/"
    cat >"$WORK/fonts.conf" <<CONF
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <dir>$WORK/fonts</dir>
  <alias binding="same"><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>
  <alias binding="same"><family>system-ui</family><prefer><family>Noto Sans</family></prefer></alias>
  <match target="scan">
    <test name="family"><string>Noto Sans SemiBold</string></test>
    <edit name="family" mode="assign" binding="same"><string>Noto Sans</string></edit>
    <edit name="style" mode="assign" binding="same"><string>SemiBold</string></edit>
  </match>
  <cachedir>$WORK/fontcache</cachedir>
</fontconfig>
CONF
    export FONTCONFIG_FILE=$WORK/fonts.conf
fi

Xvfb "$DISPLAY" -screen 0 1280x1024x24 >/dev/null 2>&1 &
XVFB_PID=$!
trap 'kill $XVFB_PID 2>/dev/null || true' EXIT
sleep 1

# Krokiet saves its state (column widths, toggled options) on exit, so every run starts from the defaults
rm -rf "$HOME_DIR/.config/krokiet"
# The first start writes the default configuration, which is then given the theme and the fixture
if [ ! -d "$HOME_DIR/.config/krokiet" ]; then
    mkdir -p "$HOME_DIR"
    HOME=$HOME_DIR SLINT_BACKEND=winit-software timeout 15 "$BIN" --exit >/dev/null 2>&1 || true
    HOME=$HOME_DIR SLINT_BACKEND=winit-software "$BIN" >"$WORK/krokiet_first.log" 2>&1 &
    FIRST=$!
    sleep 6
    kill $FIRST 2>/dev/null || true
    wait $FIRST 2>/dev/null || true
fi
python3 - "$HOME_DIR/.config/krokiet" "$THEME" "$FIXTURE" <<'PY'
import json, sys
config, theme, fixture = sys.argv[1:]
with open(f"{config}/config_general.json") as file:
    general = json.load(file)
general["dark_theme"] = theme == "dark"
with open(f"{config}/config_general.json", "w") as file:
    json.dump(general, file, indent=2)
with open(f"{config}/config_preset_0.json") as file:
    preset = json.load(file)
preset["included_paths"] = [fixture]
preset["included_paths_referenced"] = []
preset["excluded_paths"] = []
preset["recursive_search"] = True
with open(f"{config}/config_preset_0.json", "w") as file:
    json.dump(preset, file, indent=2)
PY

rm -f "$OUT"/*.png
HOME=$HOME_DIR SLINT_BACKEND=winit-software KROKIET_SCREENSHOTS=$OUT timeout 600 "$BIN" >"$WORK/krokiet_$THEME.log" 2>&1 || true
echo "$(ls "$OUT"/*.png 2>/dev/null | wc -l) screens of Krokiet in $OUT"
