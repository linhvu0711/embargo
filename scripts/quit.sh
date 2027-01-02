#!/usr/bin/env bash
# Quit the Embargo that runs, and wait until it did. It asks as its menu does:
# a killed Embargo opens again by itself.
set -euo pipefail
cd "$(dirname "$0")/.."

pgrep -x EmbargoApp > /dev/null || exit 0
osascript -e 'quit app id "io.github.linhvu0711.embargo"'
bash scripts/wait-for.sh 30 "Embargo to quit" bash -c '! pgrep -x EmbargoApp > /dev/null'
