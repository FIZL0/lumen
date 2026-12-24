#!/usr/bin/env bash
# Stop the Apollo test host: shut down this desktop's windows-vm. Its container, disk and Apollo are kept, so
# the next scripts/apollo-host/up.sh only starts it (about a minute).
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Usage: scripts/apollo-host/down.sh [--purge]
#   --purge  also uninstall Apollo from the VM and delete this desktop's state folder (web UI login); the next
#            up.sh installs Apollo again and Clients must pair again. windows-vm itself and its disk stay.
# Settings: APOLLO_HOST_STATE (default ~/.local/share/lumen-apollo-host), WINDOWS_VM_DIR (default
# ~/.local/share/windows-vm).
set -euo pipefail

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

running="$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null || echo none)"
if [ "$purge" = yes ]; then
  [ "$running" = "true" ] || { echo "apollo-host: --purge needs $name running: run up.sh first" >&2; exit 1; }
  on_vm '"C:\Program Files\Apollo\uninstall.exe" /S' >/dev/null 2>&1 || true
  on_vm 'powershell -NoProfile -Command "Remove-NetFirewallRule -Name lumen-apollo-tcp,lumen-apollo-udp -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force C:\lumen-apollo -ErrorAction SilentlyContinue"' >/dev/null 2>&1 || true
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
