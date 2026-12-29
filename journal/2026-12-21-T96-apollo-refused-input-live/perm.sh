#!/usr/bin/env bash
# T96: set the permission bitmask of the Client NAME on the Apollo test host (docs/protocol.md 9.2), as its owner
# would in Apollo's web page. Prints the Client's name and bitmask as Apollo then lists it, and no password.
# Usage: perm.sh NAME MASK     MASK is a number, such as 0x7000000 (list, view and launch only)
set -euo pipefail
mask=$(($2))
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
# shellcheck disable=SC1091
. "$state/credentials.env"
# shellcheck disable=SC1091
. "$state/host.env"
web="https://$APOLLO_HOST_ADDR:$((APOLLO_HOST_PORT + 1))"
jar="$(mktemp)"
trap 'rm -f "$jar"' EXIT
APOLLO_USER="$APOLLO_USER" APOLLO_PASS="$APOLLO_PASS" jq -n '{username: env.APOLLO_USER, password: env.APOLLO_PASS}' |
  curl -fsS -k -m 10 -c "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/login" >/dev/null
list() { curl -fsS -k -m 10 -b "$jar" "$web/api/clients/list"; }
list | jq -ce --arg n "$1" --argjson p "$mask" '.named_certs[] | select(.name == $n) | {uuid, name, display_mode,
    enable_legacy_ordering, allow_client_commands, always_use_virtual_display, perm: $p}' |
  curl -fsS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/clients/update" |
  jq -e '.status == true' >/dev/null
printf '%s: 0x%x\n' "$1" "$(list | jq -r --arg n "$1" '.named_certs[] | select(.name == $n) | .perm')"
