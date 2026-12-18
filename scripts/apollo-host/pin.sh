#!/usr/bin/env bash
# Enter a pairing PIN on the Apollo test host (on the T490): the step a person would do in Apollo's web UI.
# Start the Client's pairing request first (it waits for the PIN), then run this. See docs/test-host.md.
#
# Usage: scripts/apollo-host/pin.sh <PIN> [device-name]
#   device-name  the name Apollo gives the paired Client (default lumen-live-check)
# Apollo has no list of waiting requests: a PIN posted before the Client's request arrives is refused,
# so this retries every second for up to APOLLO_PIN_WAIT seconds (default 60).
# Exit 0 when Apollo accepted the PIN, 1 when it did not. Prints no PIN or password.
set -euo pipefail

state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
pin="${1:?usage: pin.sh <PIN> [device-name]}"
device="${2:-lumen-live-check}"
wait_s="${APOLLO_PIN_WAIT:-60}"
case "$pin" in [0-9][0-9][0-9][0-9]) ;; *) echo "apollo-host: the PIN must be 4 digits" >&2; exit 2 ;; esac

# shellcheck disable=SC1091
. "$state/credentials.env"
# shellcheck disable=SC1091
. "$state/host.env"
web="https://$APOLLO_HOST_ADDR:$((APOLLO_HOST_PORT + 1))"
jar="$(mktemp)"
trap 'rm -f "$jar"' EXIT

# Apollo's web UI has a self-signed certificate (-k). The login and PIN go as JSON on stdin, so they never
# appear on a command line.
login() {
  jq -n --arg u "$APOLLO_USER" --arg p "$APOLLO_PASS" '{username: $u, password: $p}' |
    curl -fsS -k -m 10 -c "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/login" >/dev/null
}
post_pin() {
  jq -n --arg pin "$pin" --arg name "$device" '{pin: $pin, name: $name}' |
    curl -sS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/pin"
}

deadline=$((SECONDS + wait_s))
logged_in=no
while :; do
  if [ "$logged_in" = no ] && login 2>/dev/null; then logged_in=yes; fi
  if [ "$logged_in" = yes ] && post_pin 2>/dev/null | jq -e '.status == true' >/dev/null 2>&1; then
    echo "apollo-host: PIN accepted for $device"
    exit 0
  fi
  if [ "$SECONDS" -ge "$deadline" ]; then
    [ "$logged_in" = yes ] || echo "apollo-host: could not log in to Apollo's web UI at $web" >&2
    echo "apollo-host: Apollo did not take the PIN within $wait_s s" >&2
    exit 1
  fi
  sleep 1
done
