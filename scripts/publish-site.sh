#!/usr/bin/env bash
# Put site/ on the branch gh-pages, which GitHub Pages serves. Makes the
# branch the first time. The list of updates there belongs to release.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

work="$(mktemp -d)"
pages="$work/pages"
trap 'git worktree remove --force "$pages" 2> /dev/null || true; rm -rf "$work"' EXIT

if git ls-remote --exit-code --heads origin gh-pages > /dev/null; then
  git fetch --quiet origin gh-pages
  start=FETCH_HEAD
else
  start="$(git commit-tree -m "chore: start the web page" "$(git mktree < /dev/null)")"
fi
git worktree add --quiet --detach "$pages" "$start"
find "$pages" -mindepth 1 -maxdepth 1 ! -name .git ! -name appcast.xml -exec rm -rf {} +
cp -R site/. crates/app/assets/WixMadeforDisplay.ttf docs/prototype/wix-madefor-OFL.txt "$pages/"
# Without this file, GitHub runs the page through Jekyll.
touch "$pages/.nojekyll"
bash scripts/push-pages.sh "$pages" "docs: update the web page"
