#!/usr/bin/env bash
# Deploys a Cedinia APK and starts it, then follows its log (also saved to tmp/logs/android/logcat.txt) until Ctrl+C, which stops the app on the phone; with --detach it saves a screenshot to tmp/screens/android.png and returns. Based on zelazo's tools/android_run.sh.
#   misc/android_run.sh            to the connected device (adb); when none is connected, boots the AVD `zelazo`
#   misc/android_run.sh --emulator always the emulator (headless, needs /dev/kvm; leave it with `adb emu kill`)
#   misc/android_run.sh --detach   start and return (`just androidd`)
#   misc/android_run.sh --debug    the unoptimized build (fast to build, several times slower to run); the default is optimized
# Cedinia is built with the profile `phone`, a throwaway key from tmp/ and the feature frame-log (frame timings and slow frames in the log).
# The whole logcat (every buffer, every process, debug level) goes to tmp/logs/android/<app>_<time>.log from before the start, the terminal shows only the app's own lines (tags RustStdoutStderr and cedinia, crashes, anything that names the package).
# Only the ABI of the device is built. ANDROID_SERIAL picks one of several devices. Logs: tmp/logs/android/.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
APP=cedinia
# The SDK is ~/.android-sdk (the directory zelazo's tools/android_setup.sh fills, shared with the container); override it with ANDROID_HOME=<sdk> and pin the NDK with ANDROID_NDK_PIN=<ndk dir>.
ANDROID_HOME="${ANDROID_HOME:-${HOME}/.android-sdk}"
if [[ ! -d "${ANDROID_HOME}" ]]; then
    echo "no Android SDK in ${ANDROID_HOME}, set ANDROID_HOME to yours" >&2
    exit 1
fi
export ANDROID_HOME PATH="${ANDROID_HOME}/platform-tools:${ANDROID_HOME}/cmdline-tools/latest/bin:${PATH}"
# The newest installed NDK, whatever ANDROID_NDK_HOME says.
ANDROID_NDK_HOME="${ANDROID_NDK_PIN:-$(ls -d "${ANDROID_HOME}"/ndk/*/ 2>/dev/null | sort -V | tail -1)}"
ANDROID_NDK_HOME="${ANDROID_NDK_HOME%/}"
if [[ ! -f "${ANDROID_NDK_HOME}/source.properties" ]]; then
    echo "no NDK under ${ANDROID_HOME}/ndk (ANDROID_HOME=${ANDROID_HOME})" >&2
    exit 1
fi
NDK_MAJOR="$(sed -n 's/^Pkg.Revision *= *\([0-9]*\)\..*/\1/p' "${ANDROID_NDK_HOME}/source.properties")"
if (( NDK_MAJOR < 30 )); then
    echo "the newest NDK in ${ANDROID_HOME}/ndk is r${NDK_MAJOR} (${ANDROID_NDK_HOME}), r30 or newer is needed (install it: sdkmanager \"ndk;30.0.16138531\")" >&2
    exit 1
fi
# cargo-apk reads several of these names, a stale one in the shell would win over ANDROID_NDK_HOME.
export ANDROID_NDK_HOME ANDROID_NDK_ROOT="${ANDROID_NDK_HOME}" ANDROID_NDK_PATH="${ANDROID_NDK_HOME}" NDK_HOME="${ANDROID_NDK_HOME}" ANDROID_SDK_ROOT="${ANDROID_HOME}"
echo "using NDK ${ANDROID_NDK_HOME} (r${NDK_MAJOR})" >&2
PACKAGE=io.github.qarmin.cedinia
LOGS=$ROOT/tmp/logs/android
mkdir -p "${LOGS}" "$ROOT/tmp/screens"

connected() { [[ -n "$(adb devices | awk 'NR > 1 && $2 == "device"')" ]]; }
if [[ " $* " == *" --emulator "* ]] && ! adb devices | grep -q '^emulator-.*device$'; then
    setsid nohup "${ANDROID_HOME}/emulator/emulator" -avd zelazo -no-window -no-audio -no-snapshot -gpu swiftshader_indirect \
        > "${LOGS}/emulator.log" 2>&1 &
    adb wait-for-device
elif [[ " $* " != *" --emulator "* ]] && ! connected; then
    echo "no device connected, booting the emulator" >&2
    exec "$0" --emulator "$@"
fi
until [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; do sleep 3; done

case "$(adb shell getprop ro.product.cpu.abi | tr -d '\r')" in
    arm64-v8a) TARGET=aarch64-linux-android ;;
    armeabi-v7a) TARGET=armv7-linux-androideabi ;;
    x86_64) TARGET=x86_64-linux-android ;;
    x86) TARGET=i686-linux-android ;;
    *) echo "unknown ABI" >&2; exit 1 ;;
esac
DEBUG=0
for arg in "$@"; do [[ "${arg}" == --debug ]] && DEBUG=1; done
echo "building ${APP} for ${TARGET}" >&2
PROFILE=phone
(( DEBUG )) && PROFILE=dev
KEYSTORE=$ROOT/cedinia/tmp/android/phone.keystore
if [[ ! -f "${KEYSTORE}" ]]; then
    mkdir -p "$(dirname "${KEYSTORE}")"
    keytool -genkeypair -keystore "${KEYSTORE}" -storepass android -keypass android -alias cedinia -keyalg RSA -keysize 2048 \
        -validity 10000 -dname "CN=cedinia test build" >&2
fi
(cargo apk build -p cedinia --lib --target "${TARGET}" --profile "${PROFILE}" --features frame-log)
APK=$ROOT/target/$([[ "${PROFILE}" == dev ]] && echo debug || echo phone)/apk/cedinia.apk
ls -lh "${APK}" >&2
# A build signed with another key (debug against phone) cannot update the installed one: it is removed first.
adb install -r "${APK}" || { adb uninstall "${PACKAGE}" >/dev/null; adb install "${APK}"; }
# So that a scan of /sdcard works at once, without clicking through the settings of Android.
for permission in READ_EXTERNAL_STORAGE WRITE_EXTERNAL_STORAGE POST_NOTIFICATIONS; do
    adb shell pm grant "${PACKAGE}" "android.permission.${permission}" 2>/dev/null || true
done
adb shell appops set "${PACKAGE}" MANAGE_EXTERNAL_STORAGE allow 2>/dev/null || true
adb logcat -c
# A bigger ring buffer, so a chatty phone does not push the start of the run out before it is read.
adb logcat -G 16M >/dev/null 2>&1 || true
FULL_LOG="${LOGS}/${APP}_$(date +%Y%m%d_%H%M%S).log"
setsid nohup adb logcat -b all -v threadtime > "${FULL_LOG}" 2>/dev/null &
LOGCAT_PID=$!
ln -sf "$(basename "${FULL_LOG}")" "${LOGS}/logcat.txt"
adb shell am start -n "${PACKAGE}/android.app.NativeActivity" >&2
# What the terminal shows: the app's tags, crash reporters and every line that names the package.
APP_LINES=" (RustStdoutStderr|cedinia|AndroidRuntime|DEBUG|libc) *:|${PACKAGE}"
if [[ " $* " == *" --detach "* ]]; then
    sleep 8
    adb exec-out screencap -p > "$ROOT/tmp/screens/android.png"
    kill "${LOGCAT_PID}" 2>/dev/null || true
    grep -E "${APP_LINES}|FATAL|panic" "${FULL_LOG}" | tail -30 || true
    echo "screenshot: tmp/screens/android.png, full log: ${FULL_LOG#"$ROOT"/} (tmp/logs/android/logcat.txt)"
    exit 0
fi
APP_PID=""
for _ in $(seq 20); do
    APP_PID="$(adb shell pidof "${PACKAGE}" | tr -d '\r')" && [[ -n "${APP_PID}" ]] && break
    sleep 0.5
done
if [[ -z "${APP_PID}" ]]; then
    kill "${LOGCAT_PID}" 2>/dev/null || true
    echo "the app did not start; the full log is in ${FULL_LOG#"$ROOT"/}, the crash:" >&2
    grep -E -A40 "FATAL EXCEPTION|Fatal signal|panicked at" "${FULL_LOG}" | head -80 >&2 || echo "(no crash found, see the log)" >&2
    exit 1
fi
echo "following the app in ${FULL_LOG#"$ROOT"/} (the whole logcat, also tmp/logs/android/logcat.txt), Ctrl+C to stop" >&2
trap 'kill "${LOGCAT_PID}" 2>/dev/null; adb shell am force-stop "${PACKAGE}"; echo "stopped ${PACKAGE}" >&2; exit 0' INT TERM
# The file keeps everything; the terminal gets the lines of the app, its pid's warnings and errors, and none of the graphics stack chatter.
tail -n +1 -F "${FULL_LOG}" | grep --line-buffered -E "${APP_LINES}| ${APP_PID} +[0-9]+ [WEF] " | grep --line-buffered -v -E 'BLASTBufferQueue|graphicBufferId|mTimestamp='
