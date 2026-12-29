#!/usr/bin/env bash
# Enter a pairing PIN on lumen's virtual test host: the step a person would do in Sunshine's web UI.
# Start the client's pairing request first (it waits for the PIN), then run this. See docs/test-host.md.
#
# Usage: scripts/test-host/pin.sh <PIN> [device-name]
#   device-name  the name the client sent in its pairing request (`devicename=`). Without it, the one
#                waiting request is used, and more than one is an error.
# Waits up to TEST_HOST_PIN_WAIT seconds (default 30) for the request to show up.
# Exit status 0 when Sunshine accepted the PIN, 1 when it did not.
# Needs curl and jq.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state="$here/state"
pin="${1:?usage: pin.sh <PIN> [device-name]}"
device="${2:-}"
wait_s="${TEST_HOST_PIN_WAIT:-30}"

# shellcheck disable=SC1091
. "$state/credentials.env"
# shellcheck disable=SC1091
. "$state/host.env"
api="https://$TEST_HOST_ADDR:$((TEST_HOST_PORT + 1))/api/pin"

# The web UI uses Sunshine's self-signed certificate, hence -k; it only listens on 127.0.0.1.
call() { curl -sS -k -m 10 -u "$TEST_HOST_USER:$TEST_HOST_PASS" "$@" "$api"; }

# Newer Sunshine lists waiting pairing requests at GET /api/pin and wants the chosen one's id with
# the PIN. Older Sunshine (and Apollo) have no list: then the PIN goes alone.
pairing_id=""
deadline=$((SECONDS + wait_s))
while :; do
  ids=""
  if list="$(call -f 2>/dev/null)" && jq -e 'type == "object"' >/dev/null 2>&1 <<<"$list"; then
    if ! jq -e 'has("pairings")' >/dev/null <<<"$list"; then
      break # a good reply with no list: this host version takes the PIN alone
    fi
  else
    list='{"pairings": []}' # the call failed: try again until the deadline
  fi
  if [ -n "$device" ]; then
    ids="$(jq -r --arg n "$device" '.pairings[] | select(.name == $n) | .id' <<<"$list")"
  else
    ids="$(jq -r '.pairings[].id' <<<"$list")"
  fi
  count="$(grep -c . <<<"$ids" || true)"
  if [ "$count" -eq 1 ]; then
    pairing_id="$ids"
    break
  fi
  if [ "$count" -gt 1 ]; then
    echo "More than one pairing request is waiting; name the device: pin.sh <PIN> <device-name>" >&2
    exit 1
  fi
  if [ "$SECONDS" -ge "$deadline" ]; then
    echo "No pairing request is waiting${device:+ from $device} after ${wait_s}s." >&2
    exit 1
  fi
  sleep 0.5
done

# The PIN goes through jq's environment and curl's stdin, so the process list shows neither command with it (it is
# still on this script's own command line).
reply="$(TEST_HOST_PIN="$pin" jq -nc --arg name "${device:-lumen-live-check}" --arg id "$pairing_id" \
  '{pin: env.TEST_HOST_PIN, name: $name} + (if $id == "" then {} else {pairing_id: $id} end)' |
  call -H 'Content-Type: application/json' --data-binary @-)"
echo "$reply"
jq -e '.status == true or .status == "true"' >/dev/null <<<"$reply"
