#!/usr/bin/env bash
# Live check of lumen's input packets: send one of each kind to lumen's virtual test host and compare
# what Sunshine decoded (its debug log) with what lumen meant to send. See docs/test-host.md.
#
# Usage: scripts/test-host/input-live.sh <pairing-dir>
#   pairing-dir  a folder outside the repo for the Client identity and the Host certificate (the same
#                one stream_live uses). Empty or missing: the script pairs first, entering the PIN itself.
#
# The test host must be up with debug logging:  TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh
# Exit status 0 when every packet was decoded with the expected fields and the Host logged no input
# error; 1 otherwise. Never point this at a person's own Host.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
dir="${1:?usage: input-live.sh <pairing-dir>}"
name="${TEST_HOST_NAME:-lumen-test-host}"
# shellcheck disable=SC1091
. "$here/state/host.env"

if ! docker container inspect "$name" >/dev/null 2>&1; then
  echo "The test host is not running: TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh" >&2
  exit 1
fi

# What Sunshine's debug log shows for each packet input_live sends, in order (one block per line).
expected=$(cat <<'EOF'
keyboard keyAction [00000003] keyCode [8041] modifiers [01] flags [00]
keyboard keyAction [00000004] keyCode [8041] modifiers [01] flags [00]
keyboard keyAction [00000003] keyCode [80A3] modifiers [10] flags [00]
keyboard keyAction [00000004] keyCode [80A3] modifiers [10] flags [00]
unicode text [lumen héllo ✓]
absolute mouse move x [100] y [200] width [1279] height [719]
relative mouse move deltaX [10] deltaY [-5]
mouse button action [00000008] button [01]
mouse button action [00000009] button [01]
mouse scroll scrollAmt1 [120]
mouse scroll scrollAmt1 [-30]
mouse hscroll scrollAmount [-120]
touch eventType [01] pointerId [00000007] x [0.25] y [0.5] pressureOrDistance [1] contactAreaMajor [0] contactAreaMinor [0] rotation [65535]
touch eventType [02] pointerId [00000007] x [0.25] y [0.5] pressureOrDistance [1] contactAreaMajor [0] contactAreaMinor [0] rotation [65535]
pen eventType [01] toolType [01] penButtons [01] x [0.75] y [0.25] pressureOrDistance [0.5] contactAreaMajor [0] contactAreaMinor [0] rotation [65535] tilt [255]
pen eventType [02] toolType [01] penButtons [00] x [0.75] y [0.25] pressureOrDistance [0.5] contactAreaMajor [0] contactAreaMinor [0] rotation [65535] tilt [255]
EOF
)

(cd "$root" && cargo build -q --locked -p lumen-proto --example input_live)
example="$root/target/debug/examples/input_live"

mkdir -p "$dir"
since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
if [ -f "$dir/host-cert.der" ]; then
  "$example" "$TEST_HOST_ADDR" "$TEST_HOST_PORT" "$dir"
else
  pin="$(shuf -i 1000-9999 -n 1)"
  "$example" "$TEST_HOST_ADDR" "$TEST_HOST_PORT" "$dir" "$pin" &
  client=$!
  "$here/pin.sh" "$pin" lumen-live-check >/dev/null
  wait "$client"
fi

log="$(docker logs --since "$since" "$name" 2>&1)"
if ! grep -q -- '--begin keyboard packet--' <<<"$log"; then
  echo "The Host logged no input packets. Is it running with TEST_HOST_LOG_LEVEL=debug?" >&2
  exit 1
fi

# Fold each "--begin <kind> packet--" ... "--end <kind> packet--" block onto one line.
decoded=$(awk '
  /--begin .* packet--/ { sub(/.*--begin /, ""); sub(/ packet--.*/, ""); block = $0; next }
  /^--end .* packet--/  { print block; block = ""; next }
  block != ""           { gsub(/ +\[/, " ["); block = block " " $0 }
' <<<"$log")

status=0
if [ "$decoded" != "$expected" ]; then
  echo "The Host decoded something other than what lumen sent:" >&2
  diff <(echo "$expected") <(echo "$decoded") >&2 || true
  status=1
fi
if grep -E 'Failed to verify tag|malformed input packet|Unknown input|Ignoring touch/pen input' <<<"$log" >&2; then
  echo "The Host logged an input error (above)." >&2
  status=1
fi
if [ "$status" -eq 0 ]; then
  echo "input-live: OK, the Host decoded all $(wc -l <<<"$expected") input packets as sent"
fi
exit "$status"
