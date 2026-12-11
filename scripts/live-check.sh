#!/usr/bin/env bash
# Live check, run by a person (never by the test gate): connect to a Host, stream its Desktop for 10 s without a
# window, and print fps and latency each second, then a summary.
#
#   scripts/live-check.sh <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait]
#
# --portrait asks for the size turned (1080x1920 for 1920x1080) when the Host can turn its display (Apollo with a
# virtual display); on other Hosts it keeps the wide size and says the picture would be turned in the window.
#
# It uses lumen's own config dir (~/.config/lumen on Linux), so a Host paired in the app streams at once. An
# unpaired Host is paired first: the script shows a PIN to type on the Host's web page (Sunshine or Apollo).
# Exits 0 when video frames were decoded. Ends the Host's app afterwards (/cancel).
set -euo pipefail
if [ $# -lt 1 ]; then
  echo "usage: $0 <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait]" >&2
  exit 2
fi
cd "$(dirname "$0")/.."
cargo build --release --locked -p lumen-app --bin lumen
args=("$@")
# Stream for 10 s unless the caller said otherwise.
case " $* " in *" --seconds "*) ;; *) args+=(--seconds 10) ;; esac
exec target/release/lumen live-check "${args[@]}"
