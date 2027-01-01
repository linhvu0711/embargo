#!/usr/bin/env bash
# Commit what changed in a checkout of gh-pages and push it. When something
# else came first, take that in and push again.
# usage: push-pages.sh <folder> <message>
set -euo pipefail

usage() { sed -n '4p' "$0" >&2; exit 64; }
[ $# -eq 2 ] || usage
case "$1" in "" | -*) usage ;; esac
[ -n "$2" ] || usage
pages="$1" message="$2"

git -C "$pages" add --all
if git -C "$pages" diff --cached --quiet; then
  echo "gh-pages is up to date" >&2
  exit 0
fi
git -C "$pages" commit --quiet -m "$message" >&2
for _ in 1 2 3; do
  if git -C "$pages" push --quiet origin HEAD:refs/heads/gh-pages >&2; then
    exit 0
  fi
  git -C "$pages" pull --quiet --rebase origin gh-pages >&2
done
echo "gh-pages was not pushed" >&2
exit 1
