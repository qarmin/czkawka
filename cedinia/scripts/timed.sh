#!/usr/bin/env bash
# usage: timed.sh <recipe> <command...>; appends "date, recipe, seconds, exit code" to tmp/logs/timings.tsv
recipe="$1"; shift
mkdir -p tmp/logs
start=$(date +%s)
"$@"
code=$?
printf '%s\t%s\t%s\t%s\n' "$(date '+%F %T')" "$recipe" "$(( $(date +%s) - start ))" "$code" >> tmp/logs/timings.tsv
exit $code
