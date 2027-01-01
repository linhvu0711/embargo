#!/usr/bin/env bash
# Build and sign target/Embargo.app.
set -euo pipefail
cd "$(dirname "$0")/.."

sparkle="$(bash scripts/sparkle.sh)"
cargo build --release --locked -p embargo-app -p embargo-cli
bash scripts/bundle.sh target/release/embargo-app target/Embargo.app Embargo io.github.linhvu0711.embargo \
  --command target/release/embargo \
  --updates "$sparkle/Sparkle.framework" \
  --resources crates/app/assets/Embargo.icns docs/prototype/wix-madefor-OFL.txt
echo "$PWD/target/Embargo.app"
