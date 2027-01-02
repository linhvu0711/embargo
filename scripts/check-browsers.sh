#!/usr/bin/env bash
# Open youtube.com in the browsers on this Mac and say where Embargo swaps it.
# usage: check-browsers.sh [--times] [browser]...
#   --times  also measure 20 swaps in each browser that passes every case
#   browser  one to test, such as Chrome. With none, every browser on this Mac
# Exits 1 when a case failed, a browser was too slow or one has no result, and
# 3 when none failed but macOS didn't allow one. The screen isn't yours for a
# few minutes.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '3,5p' scripts/check-browsers.sh >&2; exit 64; }

times=()
if [ "${1:-}" = --times ]; then
  times=(--times)
  shift
fi

# With Embargo's own ID and certificate, the check shares its permissions.
# The whole workspace, so it uses the libraries the app was built with.
cargo build --release --locked --workspace --bin check_browsers --example pictures
bash scripts/bundle.sh target/release/check_browsers target/EmbargoCheck.app EmbargoCheck io.github.linhvu0711.embargo
check="$PWD/target/EmbargoCheck.app"

browsers="$("$check/Contents/MacOS/EmbargoCheck" --list)"
known="$(cut -f 2 <<< "$browsers")"
for name in "$@"; do
  grep -qxF -- "$name" <<< "$known" || usage
done

work="$(mktemp -d)"
embargo=
finish() {
  pkill -x EmbargoCheck || true
  rm -rf "$work"
  [ -z "$embargo" ] || open "$embargo"
}
trap finish EXIT
trap 'exit 130' INT TERM

if pid="$(pgrep -x EmbargoApp)"; then
  embargo="$(ps -o comm= -p "$pid")"
  embargo="${embargo%/Contents/MacOS/*}"
  echo "Embargo was running. It opens again after the check." >&2
  bash scripts/quit.sh
fi

# Terminal may press keys once it has the Accessibility permission.
press() {
  case "$1" in
    private-window) keys='keystroke "n" using {command down, shift down}' ;;
    any) keys='key code 105' ;; # F13, which does nothing in a browser
  esac
  osascript -e "tell application \"System Events\" to $keys" >&2
}

: > "$work/all"
while IFS=$'\t' read -r id name on_mac <&3; do
  [ "$on_mac" = here ] || continue
  [ $# -eq 0 ] || [[ " $* " = *" $name "* ]] || continue
  run="$(mktemp -d "$work/run.XXXXXX")"
  target/release/examples/pictures --block-page "$run"
  mkfifo "$run/asks" "$run/answers"
  exec 4<> "$run/asks" 5<> "$run/answers"
  {
    open -n -W --stderr "$run/errors" "$check" --args "$id" "$run" ${times[@]+"${times[@]}"} || true
    echo ended >&4
  } &
  # One browser takes about 30 seconds, and 20 lost tries take 200.
  limit=300
  end=$((SECONDS + limit))
  ask=
  while [ "$ask" != ended ]; do
    left=$((end - SECONDS))
    if [ "$left" -le 0 ] || ! read -r -t "$left" ask <&4; then
      echo "Waited $limit s for the check of $name to end." >&2
      pkill -x EmbargoCheck || true
      break
    fi
    if [ "$ask" != ended ]; then
      if press "$ask"; then echo pressed; else echo refused; fi >&5
    fi
  done
  cat "$run/errors" >&2 || true
  [ -s "$run/result.txt" ] || echo "$name: the check stopped early: failed" > "$run/result.txt"
  tee -a "$work/all" < "$run/result.txt"
done 3<<< "$browsers"

for name in "$@"; do
  grep -q "^$name: " "$work/all" || echo "$name: no result: failed" | tee -a "$work/all"
done

[ -z "${GITHUB_STEP_SUMMARY:-}" ] || sed 's/^/- /' "$work/all" >> "$GITHUB_STEP_SUMMARY"
if grep -qE ': (failed|too slow)' "$work/all"; then exit 1; fi
if grep -q ': not allowed$' "$work/all"; then exit 3; fi
