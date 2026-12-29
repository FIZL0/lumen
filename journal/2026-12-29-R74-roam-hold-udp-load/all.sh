#!/usr/bin/env bash
# R74, runs on the desktop: all.sh OUT_DIR ORDER... Each ORDER is one round, a space-separated list of loads for
# run.sh, 4 roam pairs each, in another order each round so that a slow change in the air falls on every load alike.
set -euo pipefail
out="$1"
shift
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
round="${FIRST_ROUND:-1}"
for order in "$@"; do
  for load in $order; do
    echo "$(date +%T) round $round: $load"
    "$here/run.sh" "$out" "r$round-$load" "$load" 4 || echo "round $round with $load FAILED"
  done
  round=$((round + 1))
done
