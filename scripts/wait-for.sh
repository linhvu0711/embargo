#!/usr/bin/env bash
# Run a command again and again until it passes. Exits 1 at the time limit,
# and says what it waited for.
# usage: wait-for.sh <seconds> <what> <command> [argument]...
#   what  ends the sentence "Waited 5 s for ..."
set -euo pipefail

[[ $# -ge 3 && "$1" =~ ^[0-9]+$ && -n "$2" && -n "$3" ]] || { sed -n '4,5p' "$0" >&2; exit 64; }
limit="$1" what="$2"
shift 2

end=$((SECONDS + 10#$limit))
until "$@"; do
  [ "$SECONDS" -lt "$end" ] || { echo "Waited $limit s for $what." >&2; exit 1; }
  sleep 0.2
done
