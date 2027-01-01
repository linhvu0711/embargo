#!/usr/bin/env bash
# Every check a pull request runs. Stops at the first that fails.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_WARNINGS=deny

bash scripts/check-core.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --locked
