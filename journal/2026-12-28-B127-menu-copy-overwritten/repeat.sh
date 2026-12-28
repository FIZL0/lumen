#!/usr/bin/env bash
# live.sh's round, N times (default 20), quick: how often both clipboards hold the Host's text after coming back.
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
work() { swaymsg -q -s "$(echo "$run"/sway-ipc.*.sock)" workspace "$1"; sleep 1; }
ok=0 n="${1:-20}"
for i in $(seq "$n"); do
  work 2
  "$root/scripts/app-user.sh" clipboard set "A $i"
  work 1
  bash "$apollo" setclip "B $i"
  sleep 1
  work 2
  work 1
  sleep 1
  host="$(bash "$apollo" state | jq -r .clipboard)" here="$("$root/scripts/app-user.sh" clipboard get)"
  if [ "$host" = "B $i" ] && [ "$here" = "B $i" ]; then ok=$((ok + 1)); else echo "round $i: Host=$host here=$here"; fi
done
echo "$ok of $n rounds: both hold the Host's text"
