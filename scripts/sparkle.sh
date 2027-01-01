#!/usr/bin/env bash
# Get Sparkle, which installs the updates, and print the folder it is in.
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.11.2
sum=5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528
folder="$PWD/target/sparkle-$version"

# The build cache on GitHub keeps the folders in target/ but not their files.
if [ ! -f "$folder/Sparkle.framework/Versions/B/Autoupdate" ]; then
  mkdir -p target
  new="$(mktemp -d target/sparkle.XXXXXX)"
  trap 'rm -rf "$new"' EXIT
  curl -fsSL --retry 3 -o "$new/sparkle.tar.xz" \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz"
  if ! shasum -a 256 -c - >&2 <<< "$sum  $new/sparkle.tar.xz"; then
    echo "the download is not the Sparkle $version that Embargo was tested with" >&2
    exit 1
  fi
  mkdir "$new/sparkle"
  tar -xf "$new/sparkle.tar.xz" -C "$new/sparkle"
  rm -rf "$folder"
  mv "$new/sparkle" "$folder"
fi
echo "$folder"
