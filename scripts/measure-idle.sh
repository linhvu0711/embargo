#!/usr/bin/env bash
# Measure what Embargo uses while nothing blocked is open.
# usage: measure-idle.sh [percent]
#   percent  of a CPU core that is too much, 1 when left out
# Exits 1 at that much CPU or 80 MB of memory, or more.
set -euo pipefail
cd "$(dirname "$0")/.."

SECONDS_MEASURED=30
limit="${1-1}"
[[ $# -le 1 && "$limit" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { sed -n '3,4p' scripts/measure-idle.sh >&2; exit 64; }

bash scripts/build-app.sh
pkill -x EmbargoApp || true
bash scripts/wait-for.sh 10 "the Embargo that was running to quit" bash -c '! pgrep -x EmbargoApp > /dev/null'

# A home folder of its own, so the person's lists and blocks are never touched.
# Under /tmp, since the path of a socket holds 104 bytes at most.
home="$(mktemp -d /tmp/embargo.XXXXXX)"
finish() {
  pkill -x EmbargoApp || true
  rm -rf "$home"
}
trap finish EXIT
# has-window.sh waits for the block screen, so no other window may be open.
open --env "HOME=$home" target/Embargo.app --args --no-window
embargo() { HOME="$home" target/Embargo.app/Contents/MacOS/embargo "$@" > /dev/null; }
embargo list new Idle --app Calculator --site youtube.com
embargo start Idle 1h easy

# The block screen has been up once, as it has on most days.
open -a Calculator
bash scripts/wait-for.sh 30 "the block screen over Calculator" bash scripts/has-window.sh Embargo
pkill -x Calculator
bash scripts/wait-for.sh 10 "the block screen to close" bash -c 'bash scripts/has-window.sh Embargo; [ $? -eq 1 ]'
open -a Safari https://example.com/
bash scripts/wait-for.sh 60 "a window of Safari" bash scripts/has-window.sh Safari

pid="$(pgrep -x EmbargoApp)"
# ps gives hours, minutes and seconds with colons between.
cpu_seconds() { ps -o time= -p "$pid" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print s }'; }
before="$(cpu_seconds)"
sleep "$SECONDS_MEASURED"
after="$(cpu_seconds)"
bytes="$(footprint -f bytes "$pid" | awk '/Footprint:/ { for (i = 1; i < NF; i++) if ($i == "Footprint:") print $(i + 1); exit }')"

awk -v before="$before" -v after="$after" -v seconds="$SECONDS_MEASURED" -v bytes="$bytes" -v limit="$limit" 'BEGIN {
  cpu = (after - before) / seconds * 100
  memory = bytes / 1000000
  printf "Idle: %.2f%% of one CPU core, %.1f MB of memory. Too much: %s%%, 80 MB\n", cpu, memory, limit
  exit !(bytes > 0 && cpu < limit && memory < 80)
}' | tee "${GITHUB_STEP_SUMMARY:-/dev/null}"
