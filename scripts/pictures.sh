#!/usr/bin/env bash
# Draw each screen beside the prototype, in light and in dark, as
# target/pictures/<name>-<light|dark>.png. Embargo is on the left.
# usage: pictures.sh [name]...
#   name  one state of docs/prototype/states.js, all of them when left out
# CHROME=<path> uses that browser for the prototype.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '4,5p' scripts/pictures.sh >&2; exit 64; }

chrome="${CHROME:-}"
for place in google-chrome google-chrome-stable chromium chromium-browser \
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
  [ -n "$chrome" ] || chrome="$(command -v "$place" || true)"
done
[ -n "$chrome" ] || { echo "No Chrome or Chromium found. Name one with CHROME=<path>." >&2; exit 1; }

cargo build --locked -p embargo-app --example pictures
app="$PWD/target/debug/examples/pictures"

known="$("$app" --list-scenes)"
for name in "$@"; do
  grep -qx -- "$name" <<< "$known" || usage
done

out="$PWD/target/pictures"
mkdir -p "$out"
work="$(mktemp -d "$PWD/target/pictures.XXXXXX")"
trap 'rm -rf "$work"' EXIT
cp docs/prototype/states.js "$work/"
sed 's|<head>|<head><script src="states.js"></script>|' docs/prototype/embargo.html > "$work/prototype.html"

pair() {
  local name="$1" theme="$2" shot="$1-$2"
  RUNE_CPU_FIRST=only "$app" --snap "$work/$shot.png" --scene "$name" --theme "$theme" --scale 2 --settle
  cat > "$work/$shot.html" <<HTML
<body style="margin:0;display:flex;gap:20px;background:#808080;overflow:hidden">
<img src="$shot.png" width="920" height="760">
<iframe src="prototype.html#$name/$theme" style="border:0;width:1280px;height:814px;flex:none"></iframe>
HTML
  "$chrome" --headless --hide-scrollbars --force-device-scale-factor=2 --force-prefers-reduced-motion \
    --font-render-hinting=none --allow-file-access-from-files --virtual-time-budget=3000 \
    --user-data-dir="$work/$shot-profile" --window-size=1860,760 \
    --screenshot="$out/$shot.png" "file://$work/$shot.html" 2> "$work/$shot.log" \
    || { cat "$work/$shot.log" >&2; return 1; }
  echo "$out/$shot.png"
}
export -f pair
export app chrome out work

# No name has a space in it.
# shellcheck disable=SC2086
[ $# -gt 0 ] || set -- $known
for name in "$@"; do
  printf '%s\n' "$name light" "$name dark"
done | xargs -P 4 -L 1 bash -euo pipefail -c 'pair "$1" "$2"' pair
