#!/usr/bin/env bash
# Android lifecycle checks of an installed Cedinia, from the reports of GUI toolkits on Android: leaving and returning many times (leaks, "No window" panics, a dead process), Back followed by a new launch in the same process (a second android_main), and a restart after the process was killed. One PASS/FAIL line each, the whole logcat in tmp/logs/android/lifecycle/<app>.log.
#   misc/android_lifecycle_check.sh [cycles]      (default: 10)
set -uo pipefail
cd "$(dirname "$0")/.."
ANDROID_HOME="${ANDROID_HOME:-${HOME}/.android-sdk}"
export PATH="${ANDROID_HOME}/platform-tools:${PATH}"
APP=cedinia
CYCLES=${1:-10}
PACKAGE=io.github.qarmin.cedinia
OUT=tmp/logs/android/lifecycle
mkdir -p "${OUT}"
LOG=${OUT}/${APP}.log
BAD_LOG='FATAL EXCEPTION|panicked at|PANIC|No window - clearing|Fatal signal|SIGSEGV|ANR in'
MIN_PNG_BYTES=30000
status=0

pass() { echo "PASS $1 $2"; }
fail() { echo "FAIL $1 $2"; status=1; }
pid() { adb shell pidof "${PACKAGE}" | tr -d '\r'; }
start() { adb shell am start -n "${PACKAGE}/android.app.NativeActivity" >/dev/null; }
pss_kb() { adb shell dumpsys meminfo "${PACKAGE}" | awk '/TOTAL PSS:/ {print $3; exit} /^ *TOTAL +[0-9]/ {print $2; exit}'; }
focused() { adb shell dumpsys window | grep -m1 mCurrentFocus | grep -q "${PACKAGE}"; }
bad_lines() { adb logcat -d | grep -E "${BAD_LOG}" | grep -E "${PACKAGE}|cedinia|AndroidRuntime" | head -5; }
drawn() { local bytes; bytes=$(adb exec-out screencap -p | wc -c); ((bytes > MIN_PNG_BYTES)); }

adb shell am force-stop "${PACKAGE}"
adb logcat -c
start; sleep 4
first=$(pid)
[[ -n "${first}" ]] && pass start "pid ${first}" || { fail start "the app did not start"; exit 1; }
before=$(pss_kb)

for i in $(seq "${CYCLES}"); do
    adb shell input keyevent KEYCODE_HOME; sleep 1.5
    start; sleep 2
    now=$(pid)
    if [[ "${now}" != "${first}" ]]; then
        fail cycle "round ${i}: the process changed (${first} -> ${now:-none}), it died while away"
        first=${now}
    fi
done
after=$(pss_kb)
focused && drawn && pass return_cycles "${CYCLES} rounds, still in front and drawn" || fail return_cycles "not in front or a blank screen after ${CYCLES} rounds"
echo "INFO memory PSS before ${before:-?} KB, after ${after:-?} KB over ${CYCLES} rounds (a steady rise is the leak of slint#14397; the emulator draws on the CPU, only a phone with a Mali GPU tells)"

adb shell input keyevent KEYCODE_BACK
for _ in $(seq 20); do sleep 0.5; [[ -z "$(pid)" ]] && break; done
alive=$(pid)
start; sleep 4
second=$(pid)
if focused && drawn; then
    pass back_then_launch "after Back the process was ${alive:+kept (pid ${alive})}${alive:-gone}, the new launch is in front and drawn (pid ${second})"
else
    fail back_then_launch "after Back and a new launch the app is not in front or the screen is blank (process ${alive:-gone} -> ${second:-none}; slint#15381)"
fi

adb shell am force-stop "${PACKAGE}"; sleep 1
start; sleep 4
focused && drawn && pass restart_after_kill "starts again after the process was killed" || fail restart_after_kill "no window after a restart"

adb logcat -d -v threadtime > "${LOG}"
bad=$(bad_lines)
[[ -z "${bad}" ]] && pass log_clean "no panic, fatal or 'No window' lines" || { fail log_clean "found in ${LOG}:"; echo "${bad}" | cut -c1-200; }
exit "${status}"
