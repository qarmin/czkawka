#!/usr/bin/env bash
# usage: memguard.sh <command...>
# Runs the command in its own process group, with a per-process address-space cap and a watchdog
# that kills the whole group when system MemAvailable drops below MEMGUARD_MIN_MB (default 6144).
set -u
MIN_KB=$(( ${MEMGUARD_MIN_MB:-6144} * 1024 ))
ulimit -v $(( ${MEMGUARD_PROC_MB:-10240} * 1024 ))
setsid nice -n 10 "$@" &
pid=$!
pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
while kill -0 "$pid" 2>/dev/null; do
  avail=$(awk '/MemAvailable/{print $2}' /proc/meminfo)
  if [ "$avail" -lt "$MIN_KB" ]; then
    echo "memguard: MemAvailable ${avail} kB below limit, killing group $pgid" >&2
    kill -KILL -- "-$pgid" 2>/dev/null
    wait "$pid" 2>/dev/null
    exit 137
  fi
  sleep 0.3
done
wait "$pid"
