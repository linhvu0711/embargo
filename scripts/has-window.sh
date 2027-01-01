#!/usr/bin/env bash
# Exit 0 when an app has a window on screen, 1 when it has none, and
# 2 when macOS didn't say. Needs no permission. An icon in the menu bar is a
# window too, so a low one doesn't count.
# usage: has-window.sh <app name>
set -euo pipefail

[ $# -eq 1 ] || { sed -n '5p' "$0" >&2; exit 64; }
case "$1" in "" | -*) sed -n '5p' "$0" >&2; exit 64 ;; esac

found="$(osascript -l JavaScript - "$1" <<'JS'
ObjC.import('CoreGraphics');
function run([app]) {
  // 1 asks for the windows on screen, and 0 for all of them.
  const windows = $.CGWindowListCopyWindowInfo(1, 0);
  return ObjC.deepUnwrap(ObjC.castRefToObject(windows))
    .some((window) => window.kCGWindowOwnerName === app && window.kCGWindowBounds.Height > 100);
}
JS
)" || exit 2
[ "$found" = true ]
