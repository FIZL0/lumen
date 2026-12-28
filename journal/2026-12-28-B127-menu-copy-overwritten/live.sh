#!/usr/bin/env bash
# B127's live check, with a Stream already open in `LUMEN_LOG=debug scripts/app-user.sh start apollo` and T58's
# probe window running on the Host (apollo.sh setup). A is copied here and sent, B is put in the Host's clipboard
# without a Key combo, the focus leaves lumen's window and comes back; then what both clipboards hold.
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
a="A from here $RANDOM" b="${1:-B from the Host $RANDOM}"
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
work() { swaymsg -q -s "$(echo "$run"/sway-ipc.*.sock)" workspace "$1"; sleep 3; }
both() {
  echo "$1: Host=$(bash "$apollo" state | jq -c .clipboard) here=$("$root/scripts/app-user.sh" clipboard get | jq -Rsc .)"
}
hostclip "the probe answers $RANDOM"
work 2
"$root/scripts/app-user.sh" clipboard set "$a"
work 1
both "A sent"
hostclip "$b"
both "B copied on the Host"
work 2
both "left the window"
work 1
both "came back"
work 2
both "left again"
work 1
both "came back again"
grep "host clipboard request" "$root/target/app-user/lumen.log" | tail -6
