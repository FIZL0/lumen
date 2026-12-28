#!/usr/bin/env bash
# Live check of Wake with a computer that really sleeps (T167): a virtual machine that suspends to RAM. The row of
# the Host in the Host list must turn online by itself, with no press of Look again. It is never part of the test gate.
#
# scripts/wake-check.sh (T161) has the simulated computer: there the Test host only stops and starts. Here an operating
# system, with the Host in it, sleeps and goes on from where it was, and its own network card has the saved MAC.
#
# Usage: scripts/wake-vm-check.sh
#
# What it does:
#   1. Starts lumen with scripts/app-user.sh (headless sway, its own Test host), then stops that Test host.
#   2. Starts the computer: a virtual machine (scripts/wake-check/vm/) with Linux and the Test host's system and state,
#      so lumen's Pairing holds. A virtual cable joins it to lumen's network namespace (scripts/wake-check/vm_card.py).
#   3. Opens a second lumen window that knows the computer's address only, and Connects once, so that lumen saves the
#      MAC the Host gives. It must be the computer's.
#   4. Wake: the computer suspends. One press of Look again shows its row Offline; a click on the row sends Wake. The
#      computer must wake, and the row must turn online with nothing pressed. Then a Stream must start.
#   5. Wake after a lost Stream: the computer suspends during that Stream. The row must turn Offline; then as 4.
#
# Exit status 0 when every step passed, 1 otherwise. Screenshots and logs go to target/wake-vm-check/.
# Not covered: a physical network card and firmware. QEMU's cards have no Wake-on-LAN, so vm_card.py looks for the
# magic packet and tells QEMU to wake the machine.
#
# Needs: what scripts/app-user.sh needs, and /dev/kvm, nsenter, ip, python3, ImageMagick (magick) and tesseract. The
# first run builds an image of about 2 GB (lumen-wake-vm).
#
# Settings (environment): SLEEP_SECONDS   how long the computer sleeps before Wake is sent, at least (default 20)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/wake-vm-check"
app="$here/app-user.sh"
export TEST_HOST_PORT="${TEST_HOST_PORT:-62989}"
sleep_seconds="${SLEEP_SECONDS:-20}"
vm=lumen-wake-vm
vm_ip=10.77.0.2
vm_mac=52:54:00:4c:55:4d
log="$out/lumen.log"
io=""
card_pid=""
lumen_pid=""
started=""

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
for tool in nsenter ip python3 magick tesseract swaymsg docker; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
[ -w /dev/kvm ] || fail "/dev/kvm is not there or not writable"
mkdir -p "$out"

cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
  if [ -n "$io" ]; then
    docker logs "$vm" >"$out/vm.log" 2>&1 || true
    docker rm -f "$vm" >/dev/null 2>&1 || true
    [ -z "$card_pid" ] || kill "$card_pid" 2>/dev/null || true
    cp "$io/console.log" "$out/console.log" 2>/dev/null || true
    rm -f "$io/console.log" "$io/card.sock" "$io/computer.sock" "$io/commands.sock" "$io/qmp.sock"
    rmdir "$io" || true
  fi
  [ -z "$started" ] || "$app" stop >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 143' TERM INT

ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }
# Waits up to $1 seconds for the command after it to succeed.
within() {
  local end=$((SECONDS + $1))
  shift
  until "$@"; do
    [ "$SECONDS" -lt "$end" ] || return 1
    sleep 0.3
  done
}
# How many lines of file $2 hold $1; whether they are more than $3.
count() { grep -c -- "$1" "$2" || true; }
more_than() { [ "$(count "$1" "$2")" -gt "$3" ]; }
# Runs a command as root of lumen's own network namespace.
in_net() { nsenter -t "$first_pid" -U -n --preserve-credentials "$@"; }

# The Host list on the screen, as in scripts/wake-check.sh.
screen_text() {
  "$app" shot "$out/$1.png" >/dev/null
  magick "$out/$1.png" -crop 640x480+640+0 +repage -colorspace gray -resize 300% "$out/read.png"
  tesseract "$out/read.png" - --psm 6 2>/dev/null
}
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
row_says() {
  local text
  text="$(screen_text "$2")"
  grep -q "My computers" <<<"$text" || return 1
  case "$1" in
    offline) grep -q "Offline" <<<"$text" ;;
    online) grep -q "Added by address" <<<"$text" && ! grep -q "Offline" <<<"$text" ;;
  esac
}

computer_answers() { in_net curl -fsS -m 2 -o /dev/null "http://$vm_ip:$TEST_HOST_PORT/serverinfo" 2>/dev/null; }
computer_sleeps() {
  local before
  before="$(count " asleep$" "$out/card.log")"
  python3 -I -c 'import socket, sys
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.sendall(b"sleep\n")' "$io/commands.sock"
  within 30 more_than " asleep$" "$out/card.log" "$before" || fail "the computer did not suspend (log: $io/console.log)"
  ! computer_answers || fail "the computer still answers while it sleeps"
  echo "   $(tail -1 "$out/card.log")"
}
# Clicks the offline row, and follows the computer and the row until both are back. $1 names the pictures.
wake() {
  local woken awake again r
  woken="$(count " woken " "$out/card.log")"
  awake="$(count " awake$" "$out/card.log")"
  again="$(count "guest: awake again" "$io/console.log")"
  click row
  within 10 more_than " woken " "$out/card.log" "$woken" && r=1 || r=0
  check "$r" "the computer's network card got the magic packet for its MAC from the LAN"
  within 20 more_than " awake$" "$out/card.log" "$awake" && r=1 || r=0
  check "$r" "the computer woke"
  within 20 more_than "guest: awake again" "$io/console.log" "$again" && r=1 || r=0
  check "$r" "its operating system went on from where it slept"
  within 30 row_says online "$1-online" && r=1 || r=0
  check "$r" "the row turned online with nothing pressed"
  grep -E " (asleep|woken|awake)" "$out/card.log" | tail -3 | sed 's/^/   /'
}
connect() {
  local before
  before="$(count "keep awake: the screen stays on" "$log")"
  click row
  within 30 more_than "keep awake: the screen stays on" "$log" "$before"
}

started=1
"$app" start
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
first_pid=""
while read -r pid; do
  [ "$(readlink "/proc/$pid/exe" || true)" != "$root/target/release/lumen" ] || first_pid="$pid"
done <"/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value lumen-app-user.service)/cgroup.procs"
[ -n "$first_pid" ] || fail "lumen does not run"
"$app" host stop >/dev/null # its state goes into the computer

say "starting the computer"
docker build -q -t "$vm:latest" "$here/wake-check/vm" >/dev/null
! docker container inspect "$vm" >/dev/null 2>&1 || fail "a container named $vm is already there"
io="$(mktemp -d "$run/wake-vm.XXXXXX")"
docker run -d --name "$vm" --network none --device /dev/kvm -v "$io:/io" -v "$here/test-host/state:/state:ro" \
  -e GUEST_IP="$vm_ip/24" -e GUEST_PORT="$TEST_HOST_PORT" -e GUEST_MAC="$vm_mac" "$vm:latest" >/dev/null
within 60 test -S "$io/qmp.sock" || fail "the virtual machine did not start (docker logs $vm)"
# Not in_net: card_pid must be the card itself, not a shell around it.
nsenter -t "$first_pid" -U -n --preserve-credentials \
  python3 -I "$here/wake-check/vm_card.py" lan0 10.77.0.1/24 "$vm_mac" "$io" >"$out/card.log" 2>&1 &
card_pid=$!
within 120 computer_answers || fail "the Host in the computer does not answer (log: $io/console.log)"
grep "guest: ready" "$io/console.log"

say "a second lumen window, which knows only the computer"
cfg="$run/cfg-wake"
cp -r "$run/cfg" "$cfg"
toml="$(<"$cfg/lumen/lumen.toml")"
printf '%s\n' "${toml//127.0.0.1:$TEST_HOST_PORT/$vm_ip:$TEST_HOST_PORT}" >"$cfg/lumen/lumen.toml"
sway="$(echo "$run"/sway-ipc.*.sock)"
swaymsg -s "$sway" "[pid=$first_pid] move to workspace 2" >/dev/null
env -u DISPLAY XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 XDG_CONFIG_HOME="$cfg" ALSA_CONFIG_PATH=/dev/null \
  DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" LUMEN_LOG=info \
  nsenter -t "$first_pid" -U -n --preserve-credentials "$root/target/release/lumen" >"$log" 2>&1 &
lumen_pid=$!
within 30 row_says online first || fail "the computer's row is not online (picture: $out/first.png)"
connect || fail "no Stream (log: $log)"
sleep 2
"$app" input key:ctrl+alt+shift+q wait:2000
within 20 row_says online saved || fail "the Host list did not come back (picture: $out/saved.png)"
grep -q "^mac = \"$vm_mac\"" "$cfg/lumen/lumen.toml" && r=1 || r=0
check "$r" "lumen saved the computer's own MAC address"
sleep 6 # past any look that still follows the Stream's end

say "Wake: the computer sleeps"
computer_sleeps
sleep "$sleep_seconds"
click look-again # the only press of Look again: it finds the computer asleep
within 20 row_says offline wake-offline && r=1 || r=0
check "$r" "the sleeping computer's row says Offline"
wake wake
connect && r=1 || r=0
check "$r" "a Stream starts from the computer that woke"
[ "$r" = 1 ] || fail "no Stream to lose (log: $log)"
sleep 3
"$app" shot "$out/wake-stream.png" >/dev/null

say "Wake after a lost Stream: the computer sleeps during it"
computer_sleeps
within 90 row_says offline lost-offline && r=1 || r=0
check "$r" "the row says Offline"
sleep "$sleep_seconds"
wake lost
connect && r=1 || r=0
check "$r" "a Stream starts from the computer that woke"

[ "$ok" = 1 ] || fail "see above (screenshots and logs: $out)"
say "all passed (screenshots and logs: $out)"
