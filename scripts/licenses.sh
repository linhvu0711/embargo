#!/usr/bin/env bash
# Collect and verify third-party licenses for Embargo.app.
# usage: licenses.sh <output file> <sparkle license>
set -euo pipefail
cd "$(dirname "$0")/.."

usage() { sed -n '3p' "$0" >&2; exit 64; }

[ $# -eq 2 ] || usage
for value in "$1" "$2"; do
  case "$value" in "" | -*) usage ;; esac
done

python3 -B scripts/licenses.py "$1" "$2"
