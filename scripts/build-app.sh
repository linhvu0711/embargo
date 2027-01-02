#!/usr/bin/env bash
# Build and sign target/Embargo.app.
set -euo pipefail
cd "$(dirname "$0")/.."

sparkle="$(bash scripts/sparkle.sh)"
python3 -B scripts/licenses.py target/THIRD-PARTY-LICENSES.txt "$sparkle/LICENSE"
cargo build --release --locked -p embargo-app -p embargo-cli -p embargo-watcher
bash scripts/bundle.sh target/release/embargo-app target/Embargo.app Embargo io.github.linhvu0711.embargo \
  --command target/release/embargo \
  --watcher target/release/embargo-watcher \
  --updates "$sparkle/Sparkle.framework" \
  --resources crates/app/assets/Embargo.icns target/THIRD-PARTY-LICENSES.txt
echo "$PWD/target/Embargo.app"
