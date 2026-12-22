#!/usr/bin/env bash
# Live check (never run by the test gate): connect to a Host, stream its Desktop for 10 s without a window, and
# print fps and latency each second, then a summary.
#
#   scripts/live-check.sh <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait]
#                         [--send-input] [--save-frame FILE.png] [--min-fps N]
#   scripts/live-check.sh --test-host [more options]
#
# --portrait asks for the size turned (1080x1920 for 1920x1080) when the Host can turn its display (Apollo with a
# virtual display); on other Hosts it keeps the wide size and says the picture would be turned in the window.
# --send-input moves the Host's pointer back and forth and prints the input round trip. --save-frame saves the last
# decoded frame as a PNG picture and fails when it is blank. --min-fps fails below that average frame rate; the
# average leaves out the first second (setup) and the last (cut short by the stop), and --test-host warns when the
# 1-minute load average is above the core count.
# --no-audio receives the Stream's sound but plays none of it here.
#
# It uses lumen's own config dir (~/.config/lumen on Linux), so a Host paired in the app streams at once. An
# unpaired Host is paired first: the script shows a PIN to type on the Host's web page (Sunshine or Apollo).
# Exits 0 when video frames were decoded. Ends the Host's app afterwards (/cancel).
#
# --test-host needs no Host and no person: it starts the Test host (scripts/test-host/up.sh), pairs a fresh lumen
# identity with it (the script picks the PIN and enters it with scripts/test-host/pin.sh), streams 1280x720 at
# 60 fps for 10 s with --send-input and sound played here, saves a frame to target/live-check/test-host-frame.png, and fails below 30 fps,
# on a blank frame, or when lumen logs 10 or more lumen_audio warnings (the audio output must reopen itself and
# keep its errors short). It checks that the Host's log shows the input packets, then removes the container
# (scripts/test-host/down.sh; the Test host's state is kept). Options after --test-host go to the live check and
# override these. See docs/test-host.md.
set -euo pipefail
if [ $# -lt 1 ]; then
  echo "usage: $0 <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait]" >&2
  echo "       $0 --test-host [options]" >&2
  exit 2
fi
cd "$(dirname "$0")/.."
cargo build --release --locked -p lumen-app --bin lumen

if [ "$1" != "--test-host" ]; then
  args=("$@")
  # Stream for 10 s unless the caller said otherwise.
  case " $* " in *" --seconds "*) ;; *) args+=(--seconds 10) ;; esac
  exec target/release/lumen live-check "${args[@]}"
fi
shift

th=scripts/test-host
name="${TEST_HOST_NAME:-lumen-test-host}"
port="${TEST_HOST_PORT:-57989}"
frame=target/live-check/test-host-frame.png

# Debug logging makes Sunshine log every input packet it decodes, which the end of this check counts.
TEST_HOST_LOG_LEVEL=debug "$th/up.sh"

config="$(mktemp -d)"
pin_pid=""
cleanup() {
  if [ -n "$pin_pid" ]; then
    kill "$pin_pid" 2>/dev/null || true
    wait "$pin_pid" 2>/dev/null || true
  fi
  rm -rf "$config"
  "$th/down.sh" || true
}
# Only now: a failed up.sh must not remove a container this run did not start.
trap cleanup EXIT

since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
rm -f "$frame"

# A fresh identity every run, so pairing is checked too. The PIN is never printed: lumen reads it from the
# environment and pin.sh enters it on the Host once lumen's pairing request waits there.
pin="$(printf '%04d' $(( $(od -An -N2 -tu2 /dev/urandom) % 10000 )))"
"$th/pin.sh" "$pin" lumen >/dev/null &
pin_pid=$!

# A machine busier than its cores (other test gates, builds) can starve the Stream: say so, so a low fps or
# dropped frames are read with that in mind. It only warns.
load1="$(cut -d' ' -f1 /proc/loadavg 2>/dev/null || true)"
cores="$(nproc 2>/dev/null || echo 0)"
if [ -n "$load1" ] && awk -v l="$load1" -v c="$cores" 'BEGIN { exit !(c > 0 && l > c) }'; then
  echo "live-check: warning: 1-minute load average $load1 is above the $cores cores; fps may drop from starvation" >&2
fi

status=0
# lumen's log (stderr) goes to the terminal and to a file, so its audio warnings can be counted.
LUMEN_PAIR_PIN="$pin" target/release/lumen live-check "127.0.0.1:$port" --config "$config" \
  --seconds 10 --size 1280x720 --fps 60 --send-input --save-frame "$frame" --min-fps 30 "$@" \
  2> >(tee "$config/lumen.log" >&2) || status=$?
# Let tee write the last lines before they are counted.
wait $! 2>/dev/null || true

audio_warnings="$(grep -c 'WARN.*lumen_audio::' "$config/lumen.log" || true)"
if [ "$audio_warnings" -ge 10 ]; then
  echo "live-check: lumen logged $audio_warnings lumen_audio warnings (10 or more)" >&2
  status=1
else
  echo "lumen logged $audio_warnings lumen_audio warnings"
fi

if ! wait "$pin_pid"; then
  echo "live-check: the Test host did not take the pairing PIN (scripts/test-host/pin.sh failed)" >&2
  status=1
fi
pin_pid=""

# The Test host has no input device (no /dev/uinput, on purpose), but input still reaches its Xvfb screen through
# Sunshine's XTest fallback (docs/test-host.md, Limits). This check does not look at the screen; the Host's log
# shows whether the packets arrived and were decoded.
packets="$(docker logs --since "$since" "$name" 2>&1 | grep -c -- '--begin .* packet--' || true)"
if [ "$packets" -gt 0 ]; then
  echo "the Test host decoded $packets input packets"
else
  echo "live-check: the Test host logged no input packets" >&2
  status=1
fi

if [ "$status" -eq 0 ]; then
  echo "live-check --test-host: OK (frame in $frame)"
else
  echo "live-check --test-host: FAILED" >&2
fi
exit "$status"
