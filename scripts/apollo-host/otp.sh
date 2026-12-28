#!/usr/bin/env bash
# Make a one-time PIN on the Apollo test host: the step a person would do in Apollo's web UI (PIN, then OTP
# Pairing), for pairing when nobody sits at the Host. See docs/test-host.md.
#
# Usage: scripts/apollo-host/otp.sh <passphrase> [device-name]
#   passphrase   at least 4 characters; the Client needs it together with the PIN
#   device-name  the name Apollo gives the Client that pairs with it (default lumen-live-check)
# Prints only the 4-digit one-time PIN, which lasts 3 minutes and pairs one Client; a new one replaces it.
# Use a throwaway passphrase: it is on this command line. Unpair after: scripts/apollo-host/unpair.sh <device-name>.
# Exit 0 when Apollo made the PIN, 1 when it did not, 2 when the passphrase is too short.
set -euo pipefail

state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
passphrase="${1:?usage: otp.sh <passphrase> [device-name]}"
device="${2:-lumen-live-check}"
[ "${#passphrase}" -ge 4 ] || { echo "apollo-host: the passphrase must have at least 4 characters" >&2; exit 2; }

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
jq -n --arg p "$passphrase" --arg n "$device" '{passphrase: $p, deviceName: $n}' |
  curl -fsS -k -m 10 -b "$jar" -H 'Content-Type: application/json' --data-binary @- "$web/api/otp" |
  jq -er 'select(.status == true) | .otp | select(test("^[0-9]{4}$"))' ||
  { echo "apollo-host: Apollo made no one-time PIN" >&2; exit 1; }
