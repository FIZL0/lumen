#!/usr/bin/env bash
# B127's live check, with a Stream already open in `LUMEN_LOG=debug scripts/app-user.sh start apollo` and T58's
# probe window running on the Host (apollo.sh setup). A is copied here and sent, B is put in the Host's clipboard
# without a Key combo, the focus leaves lumen's window and comes back; then what both clipboards hold.
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
a="A from here $RANDOM" b="${1:-B from the Host $RANDOM}"
work() { swaymsg -q -s "$(echo "$run"/sway-ipc.*.sock)" workspace "$1"; sleep 3; }
both() {
  echo "$1: Host=$(bash "$apollo" state | jq -c .clipboard) here=$("$root/scripts/app-user.sh" clipboard get | jq -Rsc .)"
}
work 2
"$root/scripts/app-user.sh" clipboard set "$a"
work 1
both "A sent"
bash "$apollo" setclip "$b"
sleep 2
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
