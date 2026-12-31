#!/usr/bin/env bash
# Build target/fake/<name>.app, an app that behaves badly on purpose.
# usage: fake-app.sh <slow|stuck|stubborn> <name> <bundle id>
#   The bundle ID is the one of the app it stands in for.
set -euo pipefail
cd "$(dirname "$0")/.."

[ $# -eq 3 ] || { sed -n '3,4p' "$0" >&2; exit 64; }
FAKE_APP_MODE="$1" cargo build --locked -p embargo-mac --example fake_app
bash scripts/bundle.sh target/debug/examples/fake_app "target/fake/$2.app" "$2" "$3" --dock
echo "$PWD/target/fake/$2.app"
