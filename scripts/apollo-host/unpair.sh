#!/usr/bin/env bash
# Unpair Clients from the Apollo test host by name: the step a person would do in Apollo's web UI.
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Usage: scripts/apollo-host/unpair.sh <device-name>
#   Unpairs every Client named <device-name>, and those Apollo renamed '<device-name> (2)' and so on (a second
#   pairing under the same name). Other Clients stay paired.
# Exit 0 when none of them is left (also when there was none), 1 when Apollo did not answer or kept one.
# Prints no password.
set -euo pipefail

state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
device="${1:?usage: unpair.sh <device-name>}"

# shellcheck disable=SC1091
. "$state/credentials.env"
# shellcheck disable=SC1091
. "$state/host.env"
web="https://$APOLLO_HOST_ADDR:$((APOLLO_HOST_PORT + 1))"
jar="$(mktemp)"
trap 'rm -f "$jar"' EXIT

# Self-signed certificate (-k); the login goes through jq's environment and curl's stdin, never on a command line.
APOLLO_USER="$APOLLO_USER" APOLLO_PASS="$APOLLO_PASS" jq -n '{username: env.APOLLO_USER, password: env.APOLLO_PASS}' |
  curl -fsS -k -m 10 -c "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/login" >/dev/null ||
  { echo "apollo-host: could not log in to Apollo's web UI at $web" >&2; exit 1; }

ours() {
  curl -fsS -k -m 10 -b "$jar" "$web/api/clients/list" | jq -c --arg n "$device" '
    .named_certs[]? | select(.name == $n or (.name | startswith($n + " ("))) | {uuid, name}'
}
clients="$(ours)" || { echo "apollo-host: Apollo did not list its Clients" >&2; exit 1; }
while IFS= read -r c; do
  [ -n "$c" ] || continue
  if jq -c '{uuid}' <<<"$c" |
    curl -fsS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/clients/unpair" |
    jq -e '.status == true' >/dev/null 2>&1; then
    echo "apollo-host: unpaired $(jq -r .name <<<"$c")"
  fi
done <<<"$clients"
left="$(ours)" || { echo "apollo-host: Apollo did not list its Clients" >&2; exit 1; }
[ -z "$left" ] || { echo "apollo-host: still paired: $(jq -r .name <<<"$left" | paste -sd, -)" >&2; exit 1; }
[ -n "$clients" ] || echo "apollo-host: no Client named $device was paired"
