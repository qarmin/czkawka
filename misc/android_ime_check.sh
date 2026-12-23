#!/usr/bin/env bash
# Types non-ASCII text into a text field of the zelazo Cedinia through a real input method connection (ADB Keyboard commits
# text as Gboard does) and checks that the field shows it: `bash misc/android_ime_check.sh`. Emulator or phone with the
# app installed, 1080x1920 screen (the taps are coordinates of the Settings page); ADB Keyboard is downloaded to
# tmp/downloads/adbkeyboard when missing and the previous input method is restored at the end.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
package=io.github.qarmin.cedinia
ime=com.android.adbkeyboard/.AdbIME
downloads="${root}/tmp/downloads/adbkeyboard"
shots="${root}/tmp/screens/ime"
field_crop="0,1150,1080,1300"
mkdir -p "${downloads}" "${shots}"

if ! adb shell pm list packages | grep -q 'com.android.adbkeyboard'; then
    [[ -f "${downloads}/ADBKeyboard.apk" ]] || curl -sL -o "${downloads}/ADBKeyboard.apk" https://github.com/senzhk/ADBKeyBoard/raw/master/ADBKeyboard.apk
    adb install -r "${downloads}/ADBKeyboard.apk" >/dev/null
fi
previous=$(adb shell settings get secure default_input_method | tr -d '\r')
restore() { adb shell ime set "${previous}" >/dev/null 2>&1 || true; }
trap restore EXIT
adb shell ime enable "${ime}" >/dev/null
adb shell ime set "${ime}" >/dev/null

adb logcat -c
adb shell am force-stop "${package}"
adb shell monkey -p "${package}" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 4
adb shell input tap 940 1830; sleep 1
adb shell input swipe 540 1500 540 300 300; sleep 1
adb shell input swipe 540 1500 540 300 300; sleep 1
adb shell input tap 540 1250; sleep 2

shot() {
    adb exec-out screencap -p >"${shots}/$1.png"
    python3 -I - "${shots}/$1.png" "${shots}/$1_field.png" "${field_crop}" <<'PY'
import sys
from PIL import Image
Image.open(sys.argv[1]).crop(tuple(int(v) for v in sys.argv[3].split(","))).save(sys.argv[2])
PY
}

adb shell "am broadcast -a ADB_INPUT_TEXT --es msg 'zażółć gęślą jaźń'" >/dev/null
sleep 1
shot typed
adb shell "am broadcast -a ADB_INPUT_CODE --ei code 67" >/dev/null
sleep 1
shot deleted
adb shell am force-stop "${package}"
echo "the field keeps what an earlier run typed, the new text is at its end"
echo "pictures of the field: ${shots}/typed_field.png (expect: zażółć gęślą jaźń) and ${shots}/deleted_field.png (one character less)"
echo "a crash of the app would show here:"
adb logcat -d | grep -E "FATAL EXCEPTION|panicked" | grep -v adbkeyboard || echo "none"
