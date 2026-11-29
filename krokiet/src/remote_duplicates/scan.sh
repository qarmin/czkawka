set -eu

mode=$1
shift
if [ "$mode" = terminal ]; then
    if [ ! -t 2 ]; then
        printf '%s\n' 'KROKIET_PTY_UNAVAILABLE' >&2
        exit 1
    fi
    TERM=xterm
    export TERM
    printf '\000KROKIET-ROOTS\n\000'
fi

if ! command -v czkawka >/dev/null; then
    printf '%s\n' 'czkawka was not found on the remote PATH.' >&2
    exit 127
fi

roots=$1
shift
while [ "$roots" -gt 0 ]; do
    if [ ! -e "$1" ]; then
        printf 'Remote scan path does not exist: %s\n' "$1" >&2
        exit 1
    fi
    # Preserve trailing newlines in the path during shell substitution.
    canonical=$(readlink -f -- "$1" && printf '.') || exit 1
    canonical=${canonical%.}
    canonical=${canonical%?}
    printf '%s\000' "$canonical"
    shift
    roots=$((roots - 1))
done

result_dir=$(mktemp -d)
scan_pid=
watch_pid=
cleanup() {
    if [ -n "$watch_pid" ]; then
        kill "$watch_pid" 2>/dev/null || true
    fi
    if [ -n "$scan_pid" ]; then
        kill "$scan_pid" 2>/dev/null || true
        wait "$scan_pid" 2>/dev/null || true
    fi
    rm -f -- "$result_dir/results.json"
    rmdir -- "$result_dir"
}
trap cleanup EXIT
trap 'exit 130' HUP INT TERM

# A cancel request or SSH disconnect closes the scan and cleans the report.
exec 3<&0
( IFS= read -r control <&3 || true; kill -TERM "$$" ) &
watch_pid=$!
czkawka dup -C "$result_dir/results.json" -N -W "$@" </dev/null >&2 3<&- &
scan_pid=$!
wait "$scan_pid"
scan_pid=
if [ ! -s "$result_dir/results.json" ]; then
    printf '%s\n' 'czkawka did not produce a JSON report.' >&2
    exit 1
fi
if [ "$mode" = terminal ]; then
    printf '\000'
fi
cat "$result_dir/results.json"
if [ "$mode" = terminal ]; then
    printf '\000'
fi
