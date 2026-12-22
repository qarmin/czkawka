#!/usr/bin/env bash
# Usage: scripts/timed.sh <label> <command> [args...]
# Runs the command, appends "date<TAB>label<TAB>seconds<TAB>exit_code" to tmp/logs/timings.tsv
# (override with TIMINGS_FILE) and exits with the command's own exit code.
set -euo pipefail

if (($# < 2)); then
    echo "usage: $0 <label> <command> [args...]" >&2
    exit 2
fi

label="$1"
shift

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
timings_file="${TIMINGS_FILE:-${project_root}/tmp/logs/timings.tsv}"
mkdir -p "$(dirname "${timings_file}")"

start="$(date +%s)"
status=0
"$@" || status=$?
end="$(date +%s)"

printf '%s\t%s\t%s\t%s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "${label}" "$((end - start))" "${status}" >>"${timings_file}"
exit "${status}"
