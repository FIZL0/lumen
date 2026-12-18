#!/usr/bin/env bash
# Stop the Apollo test host on the T490 and remove its container. The VM's disk is kept, so the next
# scripts/apollo-host/up.sh boots it in a few minutes instead of installing Windows again.
# See docs/test-host.md, "Apollo test host on the T490".
#
# Usage: scripts/apollo-host/down.sh [--purge]
#   --purge  also delete the VM's disk and OEM folder on the T490 and this desktop's state folder
#            (web UI login, ssh key); the next up.sh installs from scratch and Clients must pair again
# Settings: APOLLO_HOST_SSH (default tp), APOLLO_HOST_STATE (default ~/.local/share/lumen-apollo-host).
set -euo pipefail

tp="${APOLLO_HOST_SSH:-tp}"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
name="lumen-apollo-host"
rdir=".local/share/lumen-apollo-host"
purge=no
case "${1:-}" in
  --purge) purge=yes ;;
  "") ;;
  *) echo "usage: down.sh [--purge]" >&2; exit 2 ;;
esac
on_tp() { ssh -o BatchMode=yes -o ConnectTimeout=15 "$tp" "$@"; }

on_tp true 2>/dev/null || { echo "apollo-host: the T490 ($tp) does not answer ssh" >&2; exit 1; }
if on_tp "sudo -n docker inspect $name >/dev/null 2>&1"; then
  # dockurr/windows shuts Windows down cleanly on stop; give it the 120 s it was created with.
  on_tp "sudo -n docker stop -t 120 $name >/dev/null; sudo -n docker rm $name >/dev/null"
  echo "apollo-host: stopped and removed the VM's container"
else
  echo "apollo-host: no container to stop"
fi
on_tp "rm -f $rdir/oem/apollo-creds.txt"

if [ "$purge" = yes ]; then
  # The VM's files are owned by root (the container wrote them).
  on_tp "sudo -n rm -rf \$HOME/.local/share/lumen-apollo-host"
  rm -f "$state/credentials.env" "$state/key" "$state/key.pub" "$state/known_hosts" "$state/host.env"
  rmdir "$state" 2>/dev/null || true
  echo "apollo-host: deleted the VM's disk on the T490 and this desktop's state"
fi
# Docker itself is left running on the T490; it was not enabled at boot, so a reboot stops it.
