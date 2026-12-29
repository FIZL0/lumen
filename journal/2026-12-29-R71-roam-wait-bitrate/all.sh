#!/usr/bin/env bash
# R71, runs on the desktop: all.sh OUT_DIR. Five rounds of run.sh, each with 20, 5 and 2 Mbps and no Stream, in
# another order each round, so that a slow change in the air falls on every bitrate alike. About an hour.
set -euo pipefail
out="$1"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
orders=("20000 5000 2000 0" "5000 0 20000 2000" "2000 20000 0 5000" "0 2000 5000 20000" "20000 2000 0 5000")
round=0
for order in "${orders[@]}"; do
  round=$((round + 1))
  for kbps in $order; do
    echo "$(date +%T) round $round: $kbps kbps"
    "$here/run.sh" "$out" "r$round-$kbps" "$kbps" 4 || echo "round $round at $kbps kbps FAILED"
  done
done
