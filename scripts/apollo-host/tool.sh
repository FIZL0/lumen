#!/usr/bin/env bash
# The Apollo test host's shared-tool check, for agent-runner ([run.tools.apollo] in runner.toml).
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Exit status, and the first output line:
#   0   free: Apollo's serverinfo answers in this desktop's windows-vm (at host.env's address), or the VM is
#       set up but stopped ("free (stopped: ...)"): the task that takes it runs scripts/apollo-host/up.sh
#   69  missing: line 1 is why (never set up, no windows-vm container, it is paused, or it runs but Apollo is silent)
#   75  busy: another project uses windows-vm (vm-lock.sh); line 1 is who
# The runner itself keeps lumen's tasks apart, one at a time, so lumen's own hold on the VM is not busy.
# It only reads: it starts nothing and changes nothing.
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
name="windows-vm"
missing() { echo "$1"; exit 69; }

[ -f "$state/host.env" ] || missing "the Apollo test host was never set up on this desktop: run scripts/apollo-host/up.sh"
# The container's state comes first: while it is stopped, its bridge address may belong to another container.
vm="$(docker inspect -f '{{.State.Status}}' "$name" 2>&1)" || missing "docker shows no $name container: ${vm##*$'\n'}"
# Before "stopped": another project may hold the VM while it is about to start it.
other="$("$here/vm-lock.sh" status lumen 2>&1)"
case $? in
  0) ;;
  75) echo "$other"; exit 75 ;;
  *) missing "cannot tell who uses $name: $other" ;;
esac
case "$vm" in
  exited|created) echo "free (stopped: run scripts/apollo-host/up.sh)"; exit 0 ;;
  running) ;;
  *) missing "$name is $vm, neither running nor stopped" ;;
esac
# shellcheck disable=SC1091
. "$state/host.env"
url="http://$APOLLO_HOST_ADDR:$APOLLO_HOST_PORT/serverinfo"
body="$(curl -fsS -m 8 "$url" 2>/dev/null)" ||
  missing "$name runs, but Apollo does not answer at $url"
grep -q '<root' <<<"$body" || missing "$url answers, but not with serverinfo XML"
ver="$(sed -n 's:.*<appversion>\(.*\)</appversion>.*:\1:p' <<<"$body" | head -1)"
echo "free (Apollo ${ver:-?} at $APOLLO_HOST_ADDR:$APOLLO_HOST_PORT)"
exit 0
