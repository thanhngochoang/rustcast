#!/bin/bash
# Measures the built rustCast.app: size, time to show the window, idle CPU, and
# idle memory before and after the window was opened. Takes about 35 seconds,
# briefly shows the window, and always stops what it started. Run it from a normal terminal, after bundle.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

APP=target/release/rustCast.app
BIN="$APP/Contents/MacOS/rustcast"
[[ -x "$BIN" ]] || { echo "Run scripts/bundle.sh first." >&2; exit 1; }
if pgrep -xq rustcast; then
    echo "rustCast is already running; quit it first." >&2
    exit 1
fi

PID=
stop() { [[ -z "$PID" ]] || { kill "$PID" 2>/dev/null || true; wait "$PID" 2>/dev/null || true; }; PID=; }
trap stop EXIT
# Resident memory includes pages of macOS frameworks shared with other apps;
# the footprint is what rustCast itself costs.
memory() {
    echo "%CPU and memory (KB): $(ps -o %cpu=,rss= -p "$PID")"
    footprint "$PID" 2>/dev/null | grep -m1 -o 'Footprint: [0-9.]* [KMG]B' || echo "Footprint: not available"
}

echo "Size on disk: $(du -sk "$APP" | cut -f1) KB"
echo "Showing the window 20 times:"
"$BIN" --measure-show 20 &
PID=$!
for _ in $(seq 100); do kill -0 "$PID" 2>/dev/null || break; sleep 0.2; done
stop

echo "Idle, window never opened:"
"$BIN" &
PID=$!
sleep 4
before=$(ps -o time= -p "$PID")
sleep 6
echo "CPU time after 4 s:$before, after 10 s:$(ps -o time= -p "$PID")"
memory
stop

echo "Idle again, after opening and hiding the window 5 times:"
"$BIN" --measure-show 5 --stay &
PID=$!
sleep 10
memory
stop
if pgrep -xq rustcast; then echo "WARNING: still running" >&2; exit 1; fi
echo "Stopped; nothing left running."
