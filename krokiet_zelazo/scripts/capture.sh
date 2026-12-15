#!/usr/bin/env bash
# Runs the real application in a window and records the session into tmp/capture/<time>/: the messages handled with
# their timing, every frame with its stage times and, when the kernel allows it, a samply profile. Arguments go to the app.
set -euo pipefail
cd "$(dirname "$0")/.."

dir="tmp/capture/$(date +%Y%m%d_%H%M%S)"
mkdir -p "$dir"
cargo build --profile rdebug
bin=target/rdebug/krokiet_zelazo

export ZELAZO_GPU_TIME=1
paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo 3)
if [[ "${NO_PROFILE:-0}" != 1 && "$paranoid" -le 1 ]] && command -v samply >/dev/null; then
    samply record --save-only --unstable-presymbolicate -o "$dir/profile.json.gz" -- "$bin" --capture "$dir" "$@" || true
else
    echo "no samply profile (NO_PROFILE=1, samply missing or perf_event_paranoid=$paranoid > 1): only messages and frames" >&2
    "$bin" --capture "$dir" "$@" || true
fi

python3 -I scripts/capture_summary.py "$dir"
echo "capture: $dir" >&2
[[ -f "$dir/profile.json.gz" ]] && echo "profile: samply load $dir/profile.json.gz" >&2
exit 0
