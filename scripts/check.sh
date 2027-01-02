#!/usr/bin/env bash
# The checks a pull request runs, without the speed limits and the browsers.
# Stops at the first that fails.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_WARNINGS=deny

bash scripts/check-core.sh
python3 -B -m unittest scripts/test_licenses.py
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --locked
