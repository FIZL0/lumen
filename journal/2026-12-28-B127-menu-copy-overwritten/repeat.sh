#!/usr/bin/env bash
# live.sh's round, N times (default 20), quick: how often both clipboards hold the Host's text after coming back.
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
# Puts $1 in the Host's clipboard and waits until the Host says it holds it (the probe can be slow).
hostclip() {
  bash "$apollo" setclip "$1"
  for _ in $(seq 60); do
    [ "$(bash "$apollo" state | jq -j .clipboard | base64)" != "$(printf '%s' "$1" | base64)" ] || return 0
    sleep 0.5
  done
  echo "the Host never held: $1" >&2
  return 1
}
work() { swaymsg -q -s "$(echo "$run"/sway-ipc.*.sock)" workspace "$1"; sleep 1; }
ok=0 n="${1:-20}"
for i in $(seq "$n"); do
  work 2
  "$root/scripts/app-user.sh" clipboard set "A $i"
  work 1
  hostclip "B $i"
  work 2
  work 1
  sleep 1
  host="$(bash "$apollo" state | jq -r .clipboard)" here="$("$root/scripts/app-user.sh" clipboard get)"
  if [ "$host" = "B $i" ] && [ "$here" = "B $i" ]; then ok=$((ok + 1)); else echo "round $i: Host=$host here=$here"; fi
done
echo "$ok of $n rounds: both hold the Host's text"
