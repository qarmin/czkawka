#!/usr/bin/env bash
# The perf scenarios of Cedinia, see the perf.sh of zelazo (tools/perf)
cd "$(dirname "$0")/.."
exec bash ../../zelazo/tools/perf/perf.sh cedinia "$@"
