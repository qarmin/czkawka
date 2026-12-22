#!/usr/bin/env bash
# Records the whole logcat while you use an installed Cedinia, then saves it with a screenshot and prints the lines that matter.
#   misc/android_capture.sh [seconds]      (default: 60)
# Start it, click through the scenario on the phone (the app is started for you), wait for the end. Output: tmp/logs/android/capture/<app>_<time>.log (everything, threadtime) and <app>_<time>.png.
set -euo pipefail
cd "$(dirname "$0")/.."
ANDROID_HOME="${ANDROID_HOME:-${HOME}/.android-sdk}"
export PATH="${ANDROID_HOME}/platform-tools:${PATH}"
APP=cedinia
SECONDS_TO_RECORD=${1:-60}
PACKAGE=io.github.qarmin.cedinia
OUT=tmp/logs/android/capture
mkdir -p "${OUT}"
STAMP=$(date +%H%M%S)
LOG=${OUT}/${APP}_${STAMP}.log
adb logcat -c
adb shell am start -n "${PACKAGE}/android.app.NativeActivity" >/dev/null
echo "recording ${SECONDS_TO_RECORD} s of the log of ${APP}: click through the scenario now" >&2
timeout "${SECONDS_TO_RECORD}" adb logcat -v threadtime > "${LOG}" || true
adb exec-out screencap -p > "${OUT}/${APP}_${STAMP}.png"
echo "saved ${LOG} and ${OUT}/${APP}_${STAMP}.png" >&2
echo "--- app lines about scans, errors and panics:"
grep -E " (RustStdoutStderr|cedinia) *:|FATAL|panicked|AndroidRuntime" "${LOG}" | grep -E "scan|Scan|found|Found|similar|error|Error|panic|FATAL|warn| W | E |stop|Stop" | cut -c1-230 | tail -60
