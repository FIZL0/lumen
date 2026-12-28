#!/usr/bin/env bash
# T58: give the Client NAME every permission on the Apollo test host, as pin.sh does after a normal Pairing (a
# one-time PIN Pairing gets only view and list). Usage: grant.sh NAME. Prints no password.
set -euo pipefail
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
. "$state/credentials.env"; . "$state/host.env"
web="https://$APOLLO_HOST_ADDR:$((APOLLO_HOST_PORT + 1))"
jar="$(mktemp)"; trap 'rm -f "$jar"' EXIT
APOLLO_USER="$APOLLO_USER" APOLLO_PASS="$APOLLO_PASS" jq -n '{username: env.APOLLO_USER, password: env.APOLLO_PASS}' |
  curl -fsS -k -m 10 -c "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/login" >/dev/null
curl -fsS -k -m 10 -b "$jar" "$web/api/clients/list" |
  jq -ce --arg n "$1" '.named_certs[] | select(.name == $n) | {uuid, name, display_mode, enable_legacy_ordering,
    allow_client_commands, always_use_virtual_display, perm: 119480064}' |
  curl -fsS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/clients/update"
echo
