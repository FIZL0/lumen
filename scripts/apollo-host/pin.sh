#!/usr/bin/env bash
# Enter a pairing PIN on the Apollo test host (in this desktop's windows-vm): the step a person would do in Apollo's web UI.
# Start the Client's pairing request first (it waits for the PIN), then run this. See docs/test-host.md.
#
# Usage: scripts/apollo-host/pin.sh <PIN> [device-name]
#   device-name  the name Apollo gives the paired Client (default lumen-live-check)
# Apollo has no list of waiting requests: a PIN posted before the Client's request arrives is refused,
# so this retries every second for up to APOLLO_PIN_WAIT seconds (default 60).
# Then it gives that Client every permission (see grant_all), so a second Client can launch a Stream too.
# A Client that launches the moment its pairing ends (audio_tone_live, clipboard_live) can still beat the grant
# and get 403 on that first launch; since T120 those examples wait up to 10 s for the grant after a fresh Pairing
# and retry the launch, so the first run launches too.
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

# Apollo's web UI has a self-signed certificate (-k). The login and PIN go through jq's environment and curl's
# stdin, so no command this script runs shows them (the PIN is still on this script's own command line).
login() {
  APOLLO_USER="$APOLLO_USER" APOLLO_PASS="$APOLLO_PASS" jq -n '{username: env.APOLLO_USER, password: env.APOLLO_PASS}' |
    curl -fsS -k -m 10 -c "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/login" >/dev/null
}
post_pin() {
  APOLLO_PIN="$pin" jq -n --arg name "$device" '{pin: env.APOLLO_PIN, name: $name}' |
    curl -sS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/pin"
}

# Apollo gives only its first paired Client every permission; later ones get view and list, so their Stream
# launch is refused (403). This is a test host: once the Client shows up in /api/clients/list (when its pairing
# ends), give it every permission (Apollo's PERM::_all), keeping its other settings.
# A second pairing with the same name is renamed '<name> (2)' and so on, and the older Client is still listed,
# so the Client to grant is the one that is new since before the PIN went in: its uuid is not in known_uuids.
# Apollo appends a new Client to the list, so the last such entry is the newest.
all_perm=119480064
known_uuids='[]'
list_clients() {
  curl -fsS -k -m 10 -b "$jar" "$web/api/clients/list" 2>/dev/null
}
grant_all() {
  local until=$((SECONDS + 20)) c
  while [ "$SECONDS" -lt "$until" ]; do
    c="$(list_clients | jq -c --arg n "$device" --argjson known "$known_uuids" '
      [.named_certs[]? | select((.name == $n or (.name | startswith($n + " ("))) and
        (.uuid as $u | any($known[]; . == $u) | not))] | last // empty')" || c=""
    if [ -n "$c" ]; then
      [ "$(jq -r .perm <<<"$c")" = "$all_perm" ] && return 0
      if jq -c --argjson p "$all_perm" '{uuid, name, display_mode, enable_legacy_ordering, allow_client_commands,
          always_use_virtual_display, perm: $p}' <<<"$c" |
        curl -fsS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- \
          "$web/api/clients/update" | jq -e '.status == true' >/dev/null 2>&1; then
        echo "apollo-host: gave $(jq -r .name <<<"$c") every permission"
        return 0
      fi
    fi
    sleep 0.2
  done
  echo "apollo-host: could not give $device every permission (it keeps Apollo's default: view and list)" >&2
}

deadline=$((SECONDS + wait_s))
logged_in=no
while :; do
  # The Clients paired before this PIN (its pairing ends only after Apollo takes the PIN). Without that list
  # grant_all could pick an older Client again, so no PIN goes in until it is read.
  if [ "$logged_in" = no ] && login 2>/dev/null &&
    known_uuids="$(list_clients | jq -ce '[.named_certs[]?.uuid]')"; then
    logged_in=yes
  fi
  if [ "$logged_in" = yes ] && post_pin 2>/dev/null | jq -e '.status == true' >/dev/null 2>&1; then
    echo "apollo-host: PIN accepted for $device"
    grant_all
    exit 0
  fi
  if [ "$SECONDS" -ge "$deadline" ]; then
    [ "$logged_in" = yes ] || echo "apollo-host: could not log in to Apollo's web UI at $web" >&2
    echo "apollo-host: Apollo did not take the PIN within $wait_s s" >&2
    exit 1
  fi
  sleep 1
done
