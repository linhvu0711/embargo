#!/usr/bin/env bash
# The checks a pull request runs. CI runs each group from this file, in a job
# of its own, so a check added here runs in both. Stops at the first that fails.
# usage: check.sh [lint | tests]
#   lint   what core depends on, the license script, the block page's script,
#          the format, and clippy on the Mac code, on Linux too
#   tests  every test on a Mac. On Linux, the tests of the parts that build there
# Runs both when left out. The speed check, scripts/measure.sh, runs in CI
# alone: its limits are for GitHub's Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '4,7p' scripts/check.sh >&2; exit 64; }

check() {
  echo "== $*" >&2
  "$@" || { echo "check.sh: this check failed: $*" >&2; exit 1; }
}

# In a subshell, so a warning stops these checks alone. The tests link programs,
# and the linker's warnings are not about Embargo's code.
lint() (
  export CARGO_BUILD_WARNINGS=deny
  target=aarch64-apple-darwin
  if [ ! -d "$(rustc --print target-libdir --target "$target")" ]; then
    echo "Rust can't build for the Mac yet. Run: rustup target add $target" >&2
    exit 1
  fi
  if ! command -v node > /dev/null; then
    echo "There is no Node yet. Get it from https://nodejs.org" >&2
    exit 1
  fi
  check bash scripts/check-core.sh
  check python3 -B -m unittest scripts/test_licenses.py
  check node --test crates/app/src/talk.test.js
  check cargo fmt --all --check
  check cargo clippy --workspace --all-targets --locked --target "$target"
)

# In release, as CI builds the app, so both share one set of libraries.
tests() {
  if [ "$(uname)" = Darwin ]; then
    check cargo test --release --workspace --locked --lib --bins
    return
  fi
  local crate mac_only=(embargo-cli embargo-mac embargo-watcher) skip=()
  for crate in "${mac_only[@]}"; do skip+=(--exclude "$crate"); done
  check cargo test --release --workspace --locked --lib "${skip[@]}"
  echo "Left to the Mac: the tests of ${mac_only[*]}, and of embargo-app's main.rs." >&2
}

case "$*" in
  "") lint; tests ;;
  lint | tests) "$1" ;;
  *) usage ;;
esac
