#!/usr/bin/env bash
# Draw each screen beside the prototype, in light and in dark, as
# target/pictures/<name>-<light|dark>.png. Embargo is on the left.
# usage: pictures.sh [name]...
#   name  one state of docs/prototype/states.js, all of them when left out
# Draws the prototype with CHROME=<path>, else with Chrome or Chromium from the
# system, else with the newest Chromium that Playwright downloaded.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '4,5p' scripts/pictures.sh >&2; exit 64; }

chrome="${CHROME:-}"
for place in google-chrome google-chrome-stable chromium chromium-browser \
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
  [ -n "$chrome" ] || chrome="$(command -v "$place" || true)"
done
# Playwright's own, the newest version first.
while IFS= read -r place; do
  [ -n "$chrome" ] || chrome="$(command -v "$place" || true)"
done < <(printf '%s\n' "$HOME"/.cache/ms-playwright/chromium-*/chrome-linux*/chrome \
  "$HOME"/Library/Caches/ms-playwright/chromium-*/chrome-mac*/*.app/Contents/MacOS/* | sort -rV)
[ -n "$chrome" ] || { echo "No Chrome or Chromium found. Name one with CHROME=<path>." >&2; exit 1; }

cargo build --locked -p embargo-app --example pictures
app="$PWD/target/debug/examples/pictures"

known="$("$app" --list)"
for name in "$@"; do
  grep -qx -- "$name" <<< "$known" || usage
done

out="$PWD/target/pictures"
mkdir -p "$out"
work="$(mktemp -d "$PWD/target/pictures.XXXXXX")"
trap 'rm -rf "$work"' EXIT
cp docs/prototype/states.js "$work/"
cp crates/app/assets/WixMadeforDisplay.ttf "$work/font.ttf"
sed 's|<head>|<head><script src="states.js"></script>|' docs/prototype/embargo.html > "$work/prototype.html"

pair() {
  local name="$1" theme="$2" shot="$1-$2" drawn file width height embargo
  drawn="$(RUNE_CPU_FIRST=only "$app" "$name" "$theme" "$work")"
  read -r file width height <<< "$drawn"
  case "$file" in
    *.html) embargo="<iframe src=\"$file\" style=\"border:0;width:${width}px;height:${height}px;flex:none\"></iframe>" ;;
    *) embargo="<img src=\"$file\" width=\"$width\">" ;;
  esac
  cat > "$work/$shot-pair.html" <<HTML
<body style="margin:0;display:flex;gap:20px;background:#808080;overflow:hidden;align-items:start">
$embargo
<iframe src="prototype.html#$name/$theme" style="border:0;width:1280px;height:814px;flex:none"></iframe>
HTML
  "$chrome" --headless --hide-scrollbars --force-device-scale-factor=2 --force-prefers-reduced-motion \
    --font-render-hinting=none --allow-file-access-from-files --virtual-time-budget=3000 \
    --user-data-dir="$work/$shot-profile" --window-size=$((2 * width + 20)),"$height" \
    --screenshot="$out/$shot.png" "file://$work/$shot-pair.html" 2> "$work/$shot.log" \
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
