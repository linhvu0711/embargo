#!/usr/bin/env bash
# Measure what Embargo uses while nothing blocked is open. Exits 1 at 1% of a
# CPU core or 80 MB of memory, or more.
set -euo pipefail
cd "$(dirname "$0")/.."

SECONDS_MEASURED=30

bash scripts/build-app.sh
pkill -x Embargo && sleep 1 || true
open target/Embargo.app
trap 'pkill -x Embargo || true' EXIT
sleep 2

# The block screen has been up once, as it has on most days.
open -a Calculator
sleep 5
pkill -x Calculator
open -a Safari https://example.com/
sleep 5

pid="$(pgrep -x Embargo)"
# ps gives hours, minutes and seconds with colons between.
cpu_seconds() { ps -o time= -p "$pid" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print s }'; }
before="$(cpu_seconds)"
sleep "$SECONDS_MEASURED"
after="$(cpu_seconds)"
bytes="$(footprint -f bytes "$pid" | awk '/Footprint:/ { for (i = 1; i < NF; i++) if ($i == "Footprint:") print $(i + 1); exit }')"

awk -v before="$before" -v after="$after" -v seconds="$SECONDS_MEASURED" -v bytes="$bytes" 'BEGIN {
  cpu = (after - before) / seconds * 100
  memory = bytes / 1000000
  printf "Idle: %.2f%% of one CPU core, %.1f MB of memory\n", cpu, memory
  exit !(bytes > 0 && cpu < 1 && memory < 80)
}' | tee "${GITHUB_STEP_SUMMARY:-/dev/null}"
