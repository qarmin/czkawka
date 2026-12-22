#!/usr/bin/env bash
# Measures the cold start of the installed Cedinia app, without rebuilding: force-stop, clear logcat, `am start -W`, wait, save the whole logcat.
#   misc/android_startup.sh [runs] [wait_seconds]     (defaults: 3 12)
# Results: tmp/logs/android/startup/<app>_<run>.log (full logcat, threadtime) and summary.txt (am start -W times, the `Displayed` line of the system, the first and last app log line).
# `am start -W` TotalTime is the time until the first frame of the activity is drawn; compare it with the first/last RustStdoutStderr timestamps to see what the app itself spends.
set -euo pipefail
cd "$(dirname "$0")/.."
ANDROID_HOME="${ANDROID_HOME:-${HOME}/.android-sdk}"
export PATH="${ANDROID_HOME}/platform-tools:${PATH}"
RUNS=${1:-3}
WAIT=${2:-12}
APP_TAG=' [VDIWEF] (RustStdoutStderr|cedinia) *:'
OUT=tmp/logs/android/startup
mkdir -p "${OUT}"
SUMMARY=${OUT}/summary.txt
: > "${SUMMARY}"

measure() {
    local app=$1 package=$2
    if ! adb shell pm path "${package}" | grep -q package:; then
        echo "${app}: ${package} is not installed (just androidd)" | tee -a "${SUMMARY}"
        return
    fi
    for run in $(seq "${RUNS}"); do
        adb shell am force-stop "${package}"
        sleep 2
        adb logcat -c
        local started
        started=$(adb shell am start -W -n "${package}/android.app.NativeActivity" | tr -d '\r' | grep -E 'ThisTime|TotalTime|WaitTime' | tr '\n' ' ')
        sleep "${WAIT}"
        local log=${OUT}/${app}_${run}.log
        adb logcat -d -v threadtime > "${log}"
        local displayed first last
        displayed=$(grep -m1 "Displayed ${package}" "${log}" | sed 's/^.*Displayed/Displayed/' || true)
        first=$(grep -m1 -E "${APP_TAG}" "${log}" | cut -c1-120 || true)
        last=$(grep -E "${APP_TAG}" "${log}" | tail -1 | cut -c1-120 || true)
        {
            echo "== ${app} run ${run}: ${started}"
            echo "   ${displayed}"
            echo "   first app log: ${first}"
            echo "   last app log:  ${last}"
        } | tee -a "${SUMMARY}"
    done
}

measure cedinia io.github.qarmin.cedinia
echo "summary: ${SUMMARY}, logs: ${OUT}/" >&2
