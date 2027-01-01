#!/usr/bin/env bash
# Fail when core can reach macOS or a screen.
set -euo pipefail
cd "$(dirname "$0")/.."

# serde only turns a value into text and back. Its macros run while building,
# so they are left out.
others="$(cargo tree --locked -p embargo-core -e normal,build,no-proc-macro --prefix none | tail -n +2 | awk '$1 != "serde" && $1 != "serde_core" { print $1 }' | sort -u | paste -sd ' ' -)"
if [ -n "$others" ]; then
  echo "core may not depend on: $others" >&2
  exit 1
fi

# A target with no std, no macOS and no screen. On the Mac target,
# "extern crate std" brings all of it back, also in a no_std crate.
cargo check --locked -p embargo-core --target aarch64-unknown-none

# Code for macOS alone would be left out of that target.
if grep -rnE 'extern crate std|target_(os|vendor|family|env)' crates/core; then
  echo "core may not hold code for one system" >&2
  exit 1
fi
