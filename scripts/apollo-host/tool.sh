#!/usr/bin/env bash
# The Apollo test host's shared-tool check, for agent-runner ([run.tools.apollo] in runner.toml).
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Exit status, and the first output line:
#   0   free: Apollo's serverinfo answers in this desktop's windows-vm (at host.env's address)
#   69  missing: line 1 is why (most often the VM is stopped: scripts/apollo-host/up.sh starts it)
# The runner keeps the lock itself (one task at a time), so this script never answers busy (75).
# It only reads: it starts nothing and changes nothing.
set -uo pipefail

state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
missing() { echo "$1"; exit 69; }

[ -f "$state/host.env" ] || missing "the Apollo test host was never set up on this desktop: run scripts/apollo-host/up.sh"
# shellcheck disable=SC1091
. "$state/host.env"
url="http://$APOLLO_HOST_ADDR:$APOLLO_HOST_PORT/serverinfo"
body="$(curl -fsS -m 8 "$url" 2>/dev/null)" ||
  missing "Apollo does not answer at $url: windows-vm is stopped; scripts/apollo-host/up.sh starts it"
grep -q '<root' <<<"$body" || missing "$url answers, but not with serverinfo XML"
ver="$(sed -n 's:.*<appversion>\(.*\)</appversion>.*:\1:p' <<<"$body" | head -1)"
echo "free (Apollo ${ver:-?} at $APOLLO_HOST_ADDR:$APOLLO_HOST_PORT)"
exit 0
