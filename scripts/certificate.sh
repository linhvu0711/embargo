#!/usr/bin/env bash
# Print the Developer ID certificate in this Mac's Keychain that signs Embargo.
# Ends with 1 when there is none.
set -euo pipefail

found="$(security find-identity -v -p codesigning | awk '/Developer ID Application/ { print $2; exit }')"
if [ -z "$found" ]; then
  echo "this Mac has no Developer ID certificate" >&2
  exit 1
fi
echo "$found"
