#!/usr/bin/env bash
# Measure how fast Embargo is and how much of the Mac it uses.
# usage: measure.sh [--busy | --compare <before.app> <after.app>]
#   --busy     only the CPU it uses while Safari and Chrome hold 50 tabs each
#   --compare  every number of two builds, measured in turns, as one table for
#              a pull request. The limits don't count
# Exits 1 when a number reaches its limit. The screen isn't yours meanwhile.
set -euo pipefail
cd "$(dirname "$0")/.."

# GitHub's Macs read up to twice what a real Mac reads.
idle_cpu=1
[ -z "${GITHUB_ACTIONS:-}" ] || idle_cpu=2
# 1.5 times the highest of 10 runs on GitHub's Macs, rounded up to the next
# 50 ms, 5 MB or 0.5%. The idle CPU has a goal of its own.
LIMITS="Start-up|750|ms
Hiding an app|550|ms
Block screen|300|ms
Window|300|ms
Idle CPU|$idle_cpu|%
Idle memory|30|MB
Window memory|50|MB
Busy CPU|2|%"

TRIES=5
# Of the idle and the busy measurement. Each is long, so one round.
ROUNDS=1
IDLE_SECONDS=30
BUSY_SECONDS=20

usage() { sed -n '3,6p' scripts/measure.sh >&2; exit 64; }

what="${1:-}"
case "$what/$#" in
  /0 | --busy/1)
    # shellcheck disable=SC2034 # read by its name, as ${!side}
    sides=now now=target/Embargo.app
    ;;
  --compare/3)
    sides="before after" before="$2" after="$3" TRIES=20 ROUNDS=3
    for app in "$before" "$after"; do
      [ -x "$app/Contents/MacOS/EmbargoApp" ] || { echo "$app isn't an Embargo.app." >&2; exit 1; }
    done
    ;;
  *) usage ;;
esac
if [ -n "$what" ] && pgrep -x 'Safari|Google Chrome' > /dev/null; then
  echo "Quit Safari and Chrome first. This opens 50 tabs in each and quits them." >&2
  exit 1
fi

[ "$what" = --compare ] || bash scripts/build-app.sh
# The whole workspace, so it uses the libraries the app was built with.
cargo build --release --locked --workspace --bin measure

# Under /tmp, since the path of a socket holds 104 bytes at most.
work="$(mktemp -d /tmp/embargo.XXXXXX)"
quit() {
  pkill -x "$1" || true
  bash scripts/wait-for.sh 30 "$1 to quit" bash -c '! pgrep -x "$0" > /dev/null' "$1"
}
finish() {
  pkill -x 'EmbargoApp|EmbargoMeasure|Calculator' || true
  [ -z "$what" ] || pkill -x 'Safari|Google Chrome' || true
  rm -rf "$work"
}
trap finish EXIT
bash scripts/quit.sh

# Each build has a home folder of its own, so the person's lists and blocks
# are never touched.
start() { open --env "HOME=$work/$1" "${!1}" --args --no-window; }
embargo() {
  local side="$1"
  shift
  HOME="$work/$side" "${!side}/Contents/MacOS/embargo" "$@" > /dev/null
}
for side in $sides; do
  mkdir "$work/$side"
  start "$side"
  embargo "$side" list new Idle --app Calculator --site youtube.com
  embargo "$side" start Idle 1h easy
  quit EmbargoApp
done

# ps gives hours, minutes and seconds with colons between.
cpu_seconds() { ps -o time= -p "$1" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print s }'; }
# What the running Embargo uses, as "<side> <name> <number>" with tabs between.
measure_use() {
  local side="$1" name="$2" seconds="$3" pid before after
  pid="$(pgrep -x EmbargoApp)"
  before="$(cpu_seconds "$pid")"
  sleep "$seconds"
  after="$(cpu_seconds "$pid")"
  awk -v before="$before" -v after="$after" -v seconds="$seconds" -v at="$side	$name" \
    'BEGIN { printf "%s CPU\t%.2f\n", at, (after - before) / seconds * 100 }'
  [ "$name" != Idle ] || measure_memory "$side" "$name"
}
measure_memory() {
  footprint -f bytes "$(pgrep -x EmbargoApp)" | awk -v at="$1	$2" '/Footprint:/ {
    for (i = 1; i < NF; i++) if ($i == "Footprint:") { printf "%s memory\t%.1f\n", at, $(i + 1) / 1000000; found = 1; exit }
  } END { exit !found }'
}

measure_times() {
  local n side
  for n in $(seq "$TRIES"); do
    for side in $sides; do
      target/release/measure times "${!side}" "$work/$side" "$n" | sed "s/^/$side	/"
    done
  done
}

measure_idle() {
  local side="$1"
  start "$side"
  embargo "$side" status
  # The block screen has been up once, as it has on most days.
  open -a Calculator
  bash scripts/wait-for.sh 30 "the block screen over Calculator" bash scripts/has-window.sh Embargo
  pkill -x Calculator
  bash scripts/wait-for.sh 10 "the block screen to close" bash -c 'bash scripts/has-window.sh Embargo; [ $? -eq 1 ]'
  open -a Safari https://example.com/
  bash scripts/wait-for.sh 60 "a window of Safari" bash scripts/has-window.sh Safari
  measure_use "$side" Idle "$IDLE_SECONDS"
  # The list of apps and their icons come a moment after the window.
  open "${!side}"
  bash scripts/wait-for.sh 30 "Embargo's window" bash scripts/has-window.sh Embargo
  sleep 4
  target/release/measure close
  sleep 8
  measure_memory "$side" Window
  quit EmbargoApp
}

open_tabs() {
  bash scripts/bundle.sh target/release/measure target/EmbargoMeasure.app EmbargoMeasure io.github.linhvu0711.embargo
  open -n --stdout "$work/tabs" --stderr "$work/errors" target/EmbargoMeasure.app --args tabs &
  # What it says last, on either one.
  bash scripts/wait-for.sh 120 "50 tabs in Safari and in Chrome" \
    bash -c 'cat "$0/tabs" "$0/errors" 2> /dev/null | grep -q .' "$work"
  [ -s "$work/tabs" ] || { cat "$work/errors" >&2; exit 1; }
}

measure_busy() {
  local side="$1"
  start "$side"
  embargo "$side" status
  measure_use "$side" Busy "$BUSY_SECONDS"
  quit EmbargoApp
}

in_turns() {
  local n side
  for n in $(seq "$ROUNDS"); do
    for side in $sides; do "$1" "$side"; done
  done
}

if [ "$what" != --busy ]; then
  measure_times >> "$work/numbers"
  quit Calculator
  in_turns measure_idle >> "$work/numbers"
fi
if [ -n "$what" ]; then
  open_tabs
  in_turns measure_busy >> "$work/numbers"
fi

# One line for each number, or one row with --compare. The middle try counts,
# and one that never ended is slower than every other.
report() {
  awk -F'\t' -v what="$what" '
    function show(value, unit) {
      if (value >= NEVER) return "never"
      return sprintf(unit == "ms" ? "%.0f ms" : unit == "MB" ? "%.1f MB" : "%.2f%%", value)
    }
    function median(at, n) {
      n = tries[at]
      return (sorted[at, int((n + 1) / 2)] + sorted[at, int(n / 2) + 1]) / 2
    }
    function range(at, unit) { return show(sorted[at, 1], unit) " to " show(sorted[at, tries[at]], unit) }
    BEGIN { NEVER = 1e9 }
    # The limits come first, then the numbers.
    NR == FNR { split($0, part, "|"); limit[part[1]] = part[2]; unit_of[part[1]] = part[3]; next }
    {
      at = $1 "/" $2
      value = $3 == "never" ? 2 * NEVER : $3 + 0
      for (i = ++tries[at]; i > 1 && sorted[at, i - 1] > value; i--) sorted[at, i] = sorted[at, i - 1]
      sorted[at, i] = value
      if ($3 == "never") lost[at]++
      if (!($2 in seen)) { seen[$2] = 1; names[++count] = $2 }
    }
    END {
      if (what == "--compare") print "| | Before | After | Before, fastest to slowest | After, fastest to slowest |\n|---|---|---|---|---|"
      for (i = 1; i <= count; i++) {
        name = names[i]
        if (!(name in limit)) { print "No limit for " name "." > "/dev/stderr"; exit 2 }
        unit = unit_of[name]
        if (what == "--compare") {
          b = "before/" name; a = "after/" name
          printf "| %s | %s | %s | %s | %s |\n", name, show(median(b), unit), show(median(a), unit), range(b, unit), range(a, unit)
          continue
        }
        at = "now/" name
        line = name ": " show(median(at), unit)
        if (tries[at] > 1) line = line ", " tries[at] " tries from " range(at, unit)
        line = line ". Too much: " limit[name] (unit == "%" ? "%" : " " unit)
        over = median(at) >= limit[name]
        if (over) line = line ". Over the limit"
        if (lost[at]) line = line ". Tries that never ended: " lost[at]
        if (over || lost[at]) missed = 1
        print line
      }
      exit missed
    }' <(echo "$LIMITS") "$work/numbers"
}
status=0
report > "$work/report" || status=$?
cat "$work/report"
[ -z "${GITHUB_STEP_SUMMARY:-}" ] || {
  if [ "$what" = --compare ]; then cat "$work/report"; else sed 's/^/- /' "$work/report"; fi
} >> "$GITHUB_STEP_SUMMARY"
exit "$status"
