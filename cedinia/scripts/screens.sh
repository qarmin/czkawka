#!/usr/bin/env bash
# The screens of Cedinia (the mock, a phone sized window) as PNG files named <group>__<screen>.png: bash screens.sh <output directory> [dark|light] [language tag]
set -euo pipefail
OUT=$(realpath -m "$1")
THEME=${2:-dark}
LANG_TAG=${3:-}
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
BIN=${BIN:-$ROOT/../target/debug/cedinia}
[ -x "$BIN" ] || { echo "no binary at $BIN, build it first (cargo build)" >&2; exit 1; }
HOME_SCROLL_END=706
SETTINGS_SCROLL_END=2000
mkdir -p "$OUT"
LIGHT=()
[ "$THEME" = light ] && LIGHT=(--light)
LANG_ARGS=()
[ -n "$LANG_TAG" ] && LANG_ARGS=(--lang "$LANG_TAG")
shot() { "$BIN" --png "$OUT/$1.png" "${LIGHT[@]}" "${LANG_ARGS[@]}" "${@:2}" >/dev/null; }
# The order of Tool::ALL, which is the order of the cards of the home screen.
slugs=(duplicates empty-folders similar-images empty-files temporary-files big-files broken-files bad-extensions same-music bad-names exif-remover similar-videos disk-usage file-search)
shot home__main --screen home
shot home__scrolled_end --screen home --scroll "$HOME_SCROLL_END"
for index in "${!slugs[@]}"; do
    shot "tool_idle__${slugs[$index]}" --screen idle --tool "$index"
    shot "tool__${slugs[$index]}" --screen tool --tool "$index"
done
shot tool__duplicates_scrolled --screen tool --tool 0 --scroll 600
shot sheet__select --screen selection --tool 0
shot sheet__deselect --screen deselection --tool 0
shot menu__row --screen menu --tool 0
shot "selected__duplicates" --screen selected --tool 0
shot "delete__duplicates" --screen delete --tool 0
shot compare__main --screen compare --tool 2
shot compare__info --screen compare_info --tool 2
shot compare__split --screen compare_split --tool 2
shot compare__overlay --screen compare_overlay --tool 2
shot compare__diff --screen compare_diff --tool 2
shot gallery__menu --screen menu --tool 2
shot gallery__tiles --screen gallery --tool 2
shot disk__folder --screen folder --tool 12
shot disk__delete --screen disk_delete --tool 12
shot tool__scanning --screen scanning --tool 0
shot tool__scanning_indeterminate --screen scanning_indeterminate --tool 0
shot tool__deleting --screen deleting --tool 0
shot tool__stopping --screen stopping --tool 0
shot tool__failures --screen failures --tool 0
shot selected__similar_images --screen selected --tool 2
shot selected__file_search --screen selected --tool 13
shot delete__similar_images --screen delete --tool 2
shot menu__file_search --screen menu --tool 13
LAST_TOOL=(--tool 2)
shot directories__main "${LAST_TOOL[@]}" --screen directories
shot directories__volumes "${LAST_TOOL[@]}" --screen dirs_volumes
shot directories__custom "${LAST_TOOL[@]}" --screen dirs_custom
shot directories__edit "${LAST_TOOL[@]}" --screen dirs_edit
shot directories__check "${LAST_TOOL[@]}" --screen dir_check
shot directories__check_done --screen dir_check_done
shot settings__main "${LAST_TOOL[@]}" --screen settings
shot settings__tools "${LAST_TOOL[@]}" --screen settings_tools
shot settings__info "${LAST_TOOL[@]}" --screen info
shot settings__info_end "${LAST_TOOL[@]}" --screen info --scroll "$SETTINGS_SCROLL_END"
shot settings__licenses "${LAST_TOOL[@]}" --screen licenses
shot settings__notifications "${LAST_TOOL[@]}" --screen settings_notifications
shot settings__light "${LAST_TOOL[@]}" --screen settings_light
shot settings__polish "${LAST_TOOL[@]}" --screen polish
shot settings__info_tested "${LAST_TOOL[@]}" --screen info_tested
shot settings__clear_confirm "${LAST_TOOL[@]}" --screen clear_confirm
shot settings__logs_saved "${LAST_TOOL[@]}" --screen logs_saved
shot permission__main --screen permission
echo "wrote $(ls "$OUT"/*.png | wc -l) screens to $OUT"
