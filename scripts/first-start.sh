#!/usr/bin/env bash
# Start each browser once and stop it again. A first start is slow and can
# show a welcome page, so a new Mac needs this before check-browsers.sh.
# usage: first-start.sh <app name>...
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '4p' scripts/first-start.sh >&2; exit 64; }

[ $# -ge 1 ] || usage
for app in "$@"; do
  case "$app" in "" | -*) usage ;; esac
done

for app in "$@"; do
  [ -d "/Applications/$app.app" ] || { echo "$app isn't installed." >&2; exit 1; }
  # Else macOS asks before the first open of a download, and nobody is there to
  # answer.
  sudo xattr -dr com.apple.quarantine "/Applications/$app.app" || true
  # By path: macOS can miss an app that was just installed until it opens.
  # In the background: on a new Mac, open sometimes never returns. With
  # --no-first-run, Chrome and Edge would keep their welcome for the next start.
  open -a "/Applications/$app.app" https://example.com/ --args --no-default-browser-check &
done

for app in "$@"; do
  bash scripts/wait-for.sh 120 "a window of $app" bash scripts/has-window.sh "$app"
done

for app in "$@"; do
  pkill -f "/$app.app/Contents/MacOS/" || true
done
for app in "$@"; do
  # shellcheck disable=SC2016 # the inner bash fills in the name
  bash scripts/wait-for.sh 60 "$app to quit" bash -c '! pgrep -f "/$0.app/Contents/MacOS/" > /dev/null' "$app"
done
# shellcheck disable=SC2046 # one word for each open that never returned
kill $(jobs -p) 2> /dev/null || true
