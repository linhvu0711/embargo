#!/usr/bin/env bash
# Build and sign target/Embargo.app.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked -p embargo-app -p embargo-cli
bash scripts/bundle.sh target/release/embargo-app target/Embargo.app Embargo io.github.linhvu0711.embargo --command target/release/embargo
echo "$PWD/target/Embargo.app"
