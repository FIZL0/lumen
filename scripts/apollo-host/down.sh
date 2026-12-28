#!/usr/bin/env bash
# Stop the Apollo test host: shut down this desktop's windows-vm. Its container, disk and Apollo are kept, so
# the next scripts/apollo-host/up.sh only starts it (10 s or so).
# Gives windows-vm's lock back (vm-lock.sh); refuses (75) while another project uses the VM.
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Usage: scripts/apollo-host/down.sh [--purge]
#   --purge  also uninstall Apollo from the VM and delete this desktop's state folder (web UI login); the next
#            up.sh installs Apollo again and Clients must pair again. windows-vm itself and its disk stay.
# Settings: APOLLO_HOST_STATE (default ~/.local/share/lumen-apollo-host), WINDOWS_VM_DIR (default
# ~/.local/share/windows-vm).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
vmdir="${WINDOWS_VM_DIR:-$HOME/.local/share/windows-vm}"
name="windows-vm"
purge=no
case "${1:-}" in
  --purge) purge=yes ;;
  "") ;;
  *) echo "usage: down.sh [--purge]" >&2; exit 2 ;;
esac
on_vm() {
  ssh -i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o ConnectTimeout=5 \
    -o LogLevel=ERROR -p 2222 runner@127.0.0.1 "$@"
}

# Held while it stops the VM too, for a VM that runs with nobody holding it.
rc=0
other="$("$here/vm-lock.sh" take lumen 2>&1)" || rc=$?
[ "$rc" -ne 75 ] || { echo "apollo-host: $name is in use, not stopping it: $other" >&2; exit 75; }
[ "$rc" -eq 0 ] || { echo "apollo-host: $other" >&2; exit 1; }
give_back() { # keeps the lock when the VM still runs (a --purge that failed)
  [ "$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null)" = "true" ] || "$here/vm-lock.sh" release lumen
}
trap give_back EXIT

running="$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null || echo none)"
if [ "$purge" = yes ]; then
  [ "$running" = "true" ] || { echo "apollo-host: --purge needs $name running: run up.sh first" >&2; exit 1; }
  on_vm 'ver' >/dev/null 2>&1 || { echo "apollo-host: no ssh into $name: cannot uninstall Apollo" >&2; exit 1; }
  on_vm 'if not exist C:\lumen-apollo mkdir C:\lumen-apollo' >/dev/null
  scp -q -i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o LogLevel=ERROR -P 2222 \
    "$here/uninstall.ps1" runner@127.0.0.1:C:/lumen-apollo/
  on_vm 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\lumen-apollo\uninstall.ps1' ||
    { echo "apollo-host: Apollo is still installed in $name; state kept" >&2; exit 1; }
  on_vm 'rmdir /s /q C:\lumen-apollo' >/dev/null 2>&1 || true
  rm -f "$state/credentials.env" "$state/host.env"
  rmdir "$state" 2>/dev/null || true
  echo "apollo-host: uninstalled Apollo from $name and deleted this desktop's state"
fi
if [ "$running" = "true" ]; then
  # dockurr/windows shuts Windows down cleanly on stop.
  docker stop -t 120 "$name" >/dev/null
  echo "apollo-host: stopped $name"
else
  echo "apollo-host: $name is not running"
fi
