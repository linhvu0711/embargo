#!/usr/bin/env bash
# Start each browser once and stop it again. A first start is slow and can
# show a welcome page, so a new Mac needs this before check-browsers.sh.
# usage: first-start.sh <app name>...
set -euo pipefail

usage() { sed -n '4p' "$0" >&2; exit 64; }

[ $# -ge 1 ] || usage
for app in "$@"; do
  case "$app" in "" | -*) usage ;; esac
done

for app in "$@"; do
  [ -d "/Applications/$app.app" ] || { echo "$app isn't installed." >&2; exit 1; }
  sudo xattr -dr com.apple.quarantine "/Applications/$app.app" || true
  # By path: macOS can miss an app that was just installed until it opens.
  # In the background: on a new Mac, open sometimes never returns.
  open -a "/Applications/$app.app" https://example.com/ \
    --args --no-first-run --no-default-browser-check &
done

for app in "$@"; do
  for _ in {1..60}; do
    pgrep -f "/$app.app/Contents/MacOS/" > /dev/null && continue 2
    sleep 1
  done
  echo "$app didn't start." >&2
  exit 1
done
sleep 10

for app in "$@"; do
  pkill -f "/$app.app/Contents/MacOS/" || true
done
# shellcheck disable=SC2046 # one word for each open that never returned
kill $(jobs -p) 2> /dev/null || true
