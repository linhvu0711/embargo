#!/usr/bin/env bash
# Build and sign target/Embargo.app.
set -euo pipefail
cd "$(dirname "$0")/.."

bash scripts/check-core.sh
cargo build --release --locked -p embargo-app
bash scripts/bundle.sh target/release/embargo target/Embargo.app Embargo io.github.linhvu0711.embargo
echo "$PWD/target/Embargo.app"
