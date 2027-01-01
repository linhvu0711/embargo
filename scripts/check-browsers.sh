#!/usr/bin/env bash
# Open youtube.com in every browser on this Mac and say where Embargo swaps it.
# usage: check-browsers.sh [--times] [browser]...
#   --times  also measure 20 swaps in each browser that passes every case
#   browser  one that must have a result, such as Chrome
# Exits 1 when a case failed, a browser was too slow or one has no result, and
# 3 when none failed but macOS didn't allow one. The screen isn't yours for a
# few minutes.
set -euo pipefail
cd "$(dirname "$0")/.."

times=()
if [ "${1:-}" = --times ]; then
  times=(--times)
  shift
fi
for name in "$@"; do
  grep -qxF "        name: \"$name\"," crates/mac/src/browsers.rs || { sed -n '3,5p' scripts/check-browsers.sh >&2; exit 64; }
done

# With Embargo's own ID and certificate, the check shares its permissions.
# The whole workspace, so it uses the libraries the app was built with.
cargo build --release --locked --workspace --bin check_browsers
bash scripts/bundle.sh target/release/check_browsers target/EmbargoCheck.app EmbargoCheck io.github.linhvu0711.embargo
check="$PWD/target/EmbargoCheck.app"

work="$(mktemp -d)"
embargo=
finish() {
  pkill -x EmbargoCheck || true
  rm -rf "$work"
  [ -z "$embargo" ] || open "$embargo"
}
trap finish EXIT
trap 'exit 130' INT TERM

if pid="$(pgrep -x Embargo)"; then
  embargo="$(ps -o comm= -p "$pid")"
  embargo="${embargo%/Contents/MacOS/*}"
  echo "Embargo was running. It opens again after the check." >&2
  kill "$pid"
fi

# Terminal may press keys once it has the Accessibility permission.
new_private_window() {
  osascript -e 'tell application "System Events" to keystroke "n" using {command down, shift down}' >&2
}

"$check/Contents/MacOS/EmbargoCheck" --list > "$work/browsers"
while IFS=$'\t' read -r id name <&3; do
  rm -f "$work"/result.* "$work/errors"
  open -n -W --stderr "$work/errors" "$check" --args "$id" "$work/result.txt" ${times[@]+"${times[@]}"} &
  # One browser takes about 30 seconds, and 20 lost tries take 200.
  end=$((SECONDS + 300))
  while kill -0 $! 2> /dev/null; do
    [ "$SECONDS" -lt "$end" ] || pkill -x EmbargoCheck || true
    if [ -e "$work/result.keys" ]; then
      new_private_window || touch "$work/result.refused"
      rm "$work/result.keys"
    fi
    sleep 0.2
  done
  cat "$work/errors" >&2 || true
  [ -s "$work/result.txt" ] || echo "$name: the check stopped early: failed" > "$work/result.txt"
  tee -a "$work/all" < "$work/result.txt"
done 3< "$work/browsers"

for name in "$@"; do
  grep -q "^$name: " "$work/all" || echo "$name: no result: failed" | tee -a "$work/all"
done

[ -z "${GITHUB_STEP_SUMMARY:-}" ] || sed 's/^/- /' "$work/all" >> "$GITHUB_STEP_SUMMARY"
if grep -qE ': (failed|too slow)' "$work/all"; then exit 1; fi
if grep -q ': not allowed$' "$work/all"; then exit 3; fi
