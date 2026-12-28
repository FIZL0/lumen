#!/usr/bin/env bash
# Live check of Wake in lumen's real window, with a simulated sleeping computer (T161): the row of the Host in the
# Host list must turn online by itself, with no press of Look again. It is never part of the test gate.
#
# Usage: scripts/wake-check.sh
#
# What it does:
#   1. Starts lumen with scripts/app-user.sh (headless sway, its own Test host) and Connects once, so lumen saves the
#      MAC address the Host gives, then ends the Stream.
#   2. Puts a LAN in lumen's network namespace: a virtual Ethernet cable whose far end, in a namespace of its own, is
#      the computer's network card, with the saved MAC and no IP address (scripts/wake-check/sleeping_nic.py).
#   3. Wake: stops the Test host (asleep), presses Look again once so its row says Offline, and clicks the row. The
#      card must get the magic packet from the LAN. Only then, and after BOOT_SECONDS, does the Test host start. The
#      row must turn online with nothing pressed.
#   4. Restart: Connects again, stops the Test host during the Stream and starts it after BOOT_SECONDS. The row must
#      say Offline, then turn online with nothing pressed.
#   5. Wake after a lost Stream: as 4, but the Test host starts only once the row's Wake reached the card.
#
# Exit status 0 when every step passed, 1 otherwise. Screenshots and logs go to target/wake-check/.
# Not covered: a real network card, firmware and operating system that sleep and wake.
#
# Needs: what scripts/app-user.sh needs, and nsenter, ip, python3, ImageMagick (magick) and tesseract.
#
# Settings (environment): BOOT_SECONDS   how long the computer takes to start (default 20)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/wake-check"
app="$here/app-user.sh"
boot="${BOOT_SECONDS:-20}"
nic_pid=""
started=""

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
for tool in nsenter ip python3 magick tesseract; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
mkdir -p "$out"

cleanup() {
  [ -z "$nic_pid" ] || kill "$nic_pid" 2>/dev/null || true
  [ -z "$started" ] || "$app" stop >/dev/null 2>&1 || true
}
trap cleanup EXIT

ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }

# The text lumen shows, read from a screenshot kept as $1.png.
screen_text() {
  "$app" shot "$out/$1.png" >/dev/null
  magick "$out/$1.png" -crop 640x480+640+0 +repage -colorspace gray -resize 300% "$out/read.png"
  tesseract "$out/read.png" - --psm 6 2>/dev/null
}
# Clicks the Host's row, or Look again below it. A message on top moves both down, so they are found from the
# heading My computers above them.
click() {
  local y
  "$app" shot "$out/click.png" >/dev/null
  magick "$out/click.png" -crop 640x480+640+0 +repage -colorspace gray -resize 300% "$out/read.png"
  y="$(tesseract "$out/read.png" - --psm 6 tsv 2>/dev/null |
    awk -F'\t' 'last == "My" && $12 == "computers" { print int(($8 + $10 / 2) / 3); exit } { last = $12 }')"
  [ -n "$y" ] || fail "the Host list does not show (picture: $out/click.png)"
  case "$1" in
    row) "$app" input "click:850,$((y + 46))" ;;
    look-again) "$app" input "click:960,$((y + 282))" ;;
  esac
}
# Waits up to $2 seconds until the Host list says the Host is $1 (online or offline); screenshots go to $3.png.
row_turns() {
  local text end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    text="$(screen_text "$3")"
    if grep -q "My computers" <<<"$text"; then
      case "$1" in
        offline) ! grep -q "Offline" <<<"$text" || return 0 ;;
        online) ! grep -q "Added by address" <<<"$text" || return 0 ;;
      esac
    fi
    sleep 1
  done
  return 1
}
# Runs a command as root of lumen's own network namespace.
in_lumen_net() { nsenter -t "$lumen_pid" -U -n --preserve-credentials "$@"; }

# The computer's card starts to listen, as when the computer goes to sleep.
card_sleeps() {
  # Read each time: Docker gives the Test host another MAC at every start, and lumen saves it at every Connect.
  local mac
  mac="$(sed -n 's/^mac = "\(.*\)"/\1/p' "$cfg")"
  [ -n "$mac" ] || fail "lumen saved no MAC address"
  # Not in_lumen_net: nic_pid must be the card itself, not a shell around it.
  nsenter -t "$lumen_pid" -U -n --preserve-credentials unshare -n \
    python3 -I "$here/wake-check/sleeping_nic.py" nic0 >"$out/nic.log" 2>&1 &
  nic_pid=$!
  # The far end of the cable goes into the card's namespace once that is there.
  for _ in $(seq 1 50); do
    [ "$(readlink "/proc/$nic_pid/ns/net")" != "$(readlink "/proc/$lumen_pid/ns/net")" ] &&
      [ "$(readlink "/proc/$nic_pid/ns/net")" != "$(readlink /proc/self/ns/net)" ] && break
    sleep 0.1
  done
  in_lumen_net ip link delete lan0 2>/dev/null || true # the last card's cable, if it is still there
  in_lumen_net ip link add lan0 type veth peer name nic0 address "$mac"
  in_lumen_net ip address add 10.77.0.1/24 dev lan0
  in_lumen_net ip link set lan0 up
  in_lumen_net ip link set nic0 netns "$nic_pid"
  in_lumen_net ip route replace default dev lan0
  for _ in $(seq 1 50); do grep -q "^asleep $mac" "$out/nic.log" && return 0; sleep 0.1; done
  fail "the simulated network card did not start (log: $out/nic.log)"
}
# Waits for the magic packet and ends the card, which takes the cable away with it.
card_woken() {
  for _ in $(seq 1 50); do
    if grep "^woken" "$out/nic.log"; then nic_pid=""; return 0; fi
    sleep 0.2
  done
  return 1
}
computer_starts() {
  say "the computer starts, which takes $boot s"
  sleep "$boot"
  "$app" host start >/dev/null
}
connect() {
  local before
  before="$(grep -c "keep awake: the screen stays on" "$root/target/app-user/lumen.log" || true)"
  click row
  for _ in $(seq 1 60); do
    [ "$(grep -c "keep awake: the screen stays on" "$root/target/app-user/lumen.log" || true)" -gt "$before" ] &&
      sleep 2 && return 0
    sleep 0.5
  done
  fail "no Stream (log: $root/target/app-user/lumen.log)"
}

"$app" start
started=1
cfg="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user/cfg/lumen/lumen.toml"
# lumen itself, among the service's processes.
lumen_pid=""
while read -r pid; do
  [ "$(readlink "/proc/$pid/exe" || true)" != "$root/target/release/lumen" ] || lumen_pid="$pid"
done <"/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value lumen-app-user.service)/cgroup.procs"
[ -n "$lumen_pid" ] || fail "lumen does not run"

say "Connect once, so lumen saves the Host's MAC address"
connect
"$app" input key:ctrl+alt+shift+q wait:2000
row_turns online 20 saved || fail "the Host list did not come back (picture: $out/saved.png)"
sleep 6 # past any look that still follows the Stream's end

say "Wake: the computer sleeps"
"$app" host stop >/dev/null
card_sleeps
click look-again # the only press of Look again: it finds the computer asleep
row_turns offline 20 wake-offline && r=1 || r=0
check "$r" "the sleeping computer's row says Offline"
click row
card_woken && r=1 || r=0
check "$r" "the computer's network card got the magic packet for its MAC from the LAN"
screen_text wake-sent >"$out/wake-sent.txt"
grep -i "wake sent" "$out/wake-sent.txt" || true
computer_starts
row_turns online 20 wake-online && r=1 || r=0
check "$r" "after Wake, the row turned online with nothing pressed"
[ "$r" = 1 ] || { click look-again; row_turns online 20 wake-looked || fail "the Host is not back"; }

say "Restart during a Stream"
connect
"$app" host stop >/dev/null
row_turns offline 60 restart-offline && r=1 || r=0
check "$r" "the restarting computer's row says Offline"
computer_starts
row_turns online 20 restart-online && r=1 || r=0
check "$r" "after the restart, the row turned online with nothing pressed"
[ "$r" = 1 ] || { click look-again; row_turns online 20 restart-looked || fail "the Host is not back"; }

say "Wake after a Stream was lost"
connect
"$app" host stop >/dev/null
card_sleeps
row_turns offline 60 lost-offline && r=1 || r=0
check "$r" "the lost computer's row says Offline"
click row
card_woken && r=1 || r=0
check "$r" "the computer's network card got the magic packet for its MAC from the LAN"
computer_starts
row_turns online 20 lost-online && r=1 || r=0
check "$r" "after the Wake, the row turned online with nothing pressed"

[ "$ok" = 1 ] || fail "see above (screenshots and logs: $out)"
say "all passed (screenshots and logs: $out)"
