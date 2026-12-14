#!/usr/bin/env bash
# Live check: lumen's decoded Stream audio carries the real sound the Host plays. See docs/test-host.md.
#
# Usage: scripts/test-host/audio-tone-live.sh
#   TONE_HZ  the tone to play and listen for (default 1000, whole tens of Hz)
#   PLAY_HZ  play another tone than the one listened for (default TONE_HZ): the check must then fail
#
# Starts its own Test host (container lumen-test-host-tone, base port 59989 unless TEST_HOST_NAME or
# TEST_HOST_PORT say otherwise, so it never touches a Test host another check is using), pairs a fresh Client
# identity (the PIN is picked here and entered with pin.sh, never printed), runs the audio_tone_live example,
# and, once Sunshine has made its Stream sink, plays a steady sine tone into it (PulseAudio's module-sine).
# The example passes when 1 s of the decoded audio holds that tone on both channels. The container is removed
# at the end, pass or fail. Exit status 0 on pass. Never point this at a person's own Host.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
export TEST_HOST_NAME="${TEST_HOST_NAME:-lumen-test-host-tone}"
export TEST_HOST_PORT="${TEST_HOST_PORT:-59989}"
name="$TEST_HOST_NAME"
tone_hz="${TONE_HZ:-1000}"
# The tone the Host plays; the example listens for TONE_HZ. Set it to another frequency to see the check fail.
play_hz="${PLAY_HZ:-$tone_hz}"
# The Stream sink Sunshine creates on Linux and captures from.
sink="sink-sunshine-stereo"

(cd "$root" && cargo build -q --locked -p lumen-proto --example audio_tone_live)
example="$root/target/debug/examples/audio_tone_live"

"$here/up.sh"
dir="$(mktemp -d)"
client=""
cleanup() {
  if [ -n "$client" ]; then
    kill "$client" 2>/dev/null || true
    wait "$client" 2>/dev/null || true
  fi
  rm -rf "$dir"
  "$here/down.sh" || true
}
# Only now: a failed up.sh must not remove a container this run did not start.
trap cleanup EXIT

pactl_in_host() {
  docker exec -u "$(id -u):$(id -g)" -e XDG_RUNTIME_DIR=/state/home/.run "$name" pactl "$@"
}

pin="$(shuf -i 1000-9999 -n 1)"
"$example" 127.0.0.1 "$TEST_HOST_PORT" "$dir" "$tone_hz" "$pin" &
client=$!
"$here/pin.sh" "$pin" lumen-live-check >/dev/null

# Sunshine makes its sink when the Stream starts; play the tone into it then.
played=""
for _ in $(seq 1 60); do
  if ! kill -0 "$client" 2>/dev/null; then
    break
  fi
  if pactl_in_host list short sinks 2>/dev/null | grep -q "$sink"; then
    pactl_in_host load-module module-sine sink="$sink" frequency="$play_hz" >/dev/null
    echo "audio-tone-live: the Host plays a $play_hz Hz tone into $sink"
    played=yes
    break
  fi
  sleep 0.5
done
if [ -z "$played" ]; then
  echo "audio-tone-live: Sunshine's sink $sink never appeared; sinks:" >&2
  pactl_in_host list short sinks >&2 || true
fi

status=0
wait "$client" || status=$?
client=""
if [ "$status" -eq 0 ] && [ -n "$played" ]; then
  echo "audio-tone-live: OK"
else
  echo "audio-tone-live: FAILED" >&2
  status=1
fi
exit "$status"
