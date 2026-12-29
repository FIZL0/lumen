#!/usr/bin/env bash
# B143: freeze Apollo, or cut its network, for some milliseconds during a Stream; then see which displays Windows
# lists and what lumen did. First: scripts/apollo-host/up.sh, T58's `apollo.sh setup`,
# LUMEN_LOG=debug scripts/app-user.sh start apollo, and a Stream that runs (Connect).
#   check.sh freeze|cut MS [NAME]    with a NAME, a picture before and after goes to target/b143/NAME-*.png
# The cut drops everything between the VM and this desktop, in the windows-vm container's FORWARD chain.
set -uo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/journal/2026-12-29-B143-short-freeze"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
log="$root/target/app-user/lumen.log"
vmdir="${WINDOWS_VM_DIR:-$HOME/.local/share/windows-vm}"
mkdir -p "$root/target/b143"

displays() { timeout 20 bash "$apollo" state | tr -d '\r' | grep -oE 'DISPLAY[^"]*' | paste -sd'|'; }
shot() { [ -z "${name:-}" ] || "$root/scripts/app-user.sh" shot "$root/target/b143/$name-$1.png" >/dev/null; }
name="${3:-}"
echo "== $1 $2 ms; before: $(displays)"
shot before
from=$(($(wc -l <"$log") + 1))
case "$1" in
  freeze)
    scp -q -i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o LogLevel=ERROR -P 2222 \
      "$here/freeze-ms.ps1" runner@127.0.0.1:C:/lumen-t58/
    timeout 60 bash "$apollo" vm "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\lumen-t58\\freeze-ms.ps1 -Ms $2" ;;
  cut)
    docker exec windows-vm sh -c "iptables -I FORWARD -j DROP; sleep $(awk "BEGIN{print $2/1000}"); iptables -D FORWARD -j DROP"
    echo "cut until $(date -u +%H:%M:%S.%3N)" ;;
esac
sleep "${WAIT:-8}"
echo "after: $(displays)"
shot after
tail -n "+$from" "$log" | grep -E ' (INFO|WARN|ERROR) ' | cut -c1-220
