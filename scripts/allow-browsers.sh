#!/usr/bin/env bash
# Let Embargo see these browsers' pages, as a person would in System Settings.
# usage: allow-browsers.sh <bundle ID>...
# For GitHub's Macs only: a real Mac doesn't let a script write this file.
set -euo pipefail
usage() { sed -n '3p' "$0" >&2; exit 64; }

[ $# -gt 0 ] || usage
for browser in "$@"; do
  [[ "$browser" =~ ^[A-Za-z0-9][A-Za-z0-9-]*(\.[A-Za-z0-9-]+)+$ ]] || usage
done

file="Library/Application Support/com.apple.TCC/TCC.db"
rows=
for browser in "$@"; do
  rows+="insert or replace into access
    (service, client, client_type, auth_value, auth_reason, auth_version,
     indirect_object_identifier_type, indirect_object_identifier, flags)
    values ('kTCCServiceAppleEvents', 'io.github.linhvu0711.embargo', 0, 2, 3, 1, 0, '$browser', 0);"
done
# macOS 27 keeps one or more in folders with a name of their own. macOS 26 has
# no such folder, which find counts as an error.
{ sudo find "$HOME/$file" /private/var/containers/Data/ProtectedSystem -path "*/$file" 2> /dev/null || true; } |
  while read -r db; do
    sudo sqlite3 "$db" "$rows" < /dev/null
    echo "Wrote $db"
  done
