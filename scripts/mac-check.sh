#!/usr/bin/env bash
# Live check of lumen's app window on the MacBook Air, driven over ssh: the Mac group of docs/checks.md
# (T27's "use lumen" and F13's input grab). An agent that holds the `mac` shared tool runs it; it is never
# part of the test gate.
#
# Usage: scripts/mac-check.sh
#
# What it does:
#   1. scripts/mac-tool.sh must answer free (lid open, unlocked, nobody using the Mac); exit 69 otherwise.
#   2. Copies the source to the Mac, builds lumen there (--no-default-features: VideoToolbox, no FFmpeg),
#      and compiles scripts/mac-check/keys.swift, which posts key presses as the Mac's keyboard would.
#   3. Starts its own Test host (debug log) on this machine's Tailscale address, and keeps the Mac awake.
#   4. Pairs a fresh Client identity in a throwaway HOME on the Mac, so the Mac's own lumen settings and
#      Hosts are never touched. lumen.toml there sets Input grab to Always.
#   5. Opens lumen's Host list and takes a screenshot; then `lumen connect` and a screenshot of the Stream.
#   6. Presses, in the Stream: A, Cmd alone (Super), Cmd+Tab and Ctrl+Esc. Passes when the Host's debug log
#      shows each key and lumen is still the Mac's front app after Cmd+Tab (macOS did not switch apps).
#   7. Quits lumen, removes the throwaway HOME, stops the Test host and lets the Mac sleep again.
#
# Exit status 0 when every step passed, 1 on a failure, 69 when the Mac is not free.
# Screenshots go to target/mac-check/shots/.
#
# Limits: lumen runs as a child of the Mac's ssh server, so macOS checks the ssh server's Accessibility
# permission, not lumen's: the first-run Accessibility prompt of a lumen started from Finder is not shown.
#
# Settings (environment):
#   LUMEN_MAC        ssh name of the Mac (default mba)
#   LUMEN_MAC_DIR    build folder on the Mac, kept between runs for a faster build (default lumen-mac-check)
#   TEST_HOST_BIND   the address the Mac reaches the Test host at (default: this machine's Tailscale IPv4)
#   TEST_HOST_PORT   the Test host's base port (default 62989, apart from other checks' Test hosts)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/mac-check"
shots="$out/shots"
mac="${LUMEN_MAC:-mba}"
mac_dir="${LUMEN_MAC_DIR:-lumen-mac-check}"
export TEST_HOST_NAME=lumen-test-host-mac
export TEST_HOST_PORT="${TEST_HOST_PORT:-62989}"
export TEST_HOST_LOG_LEVEL=debug

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
on_mac() { ssh -o BatchMode=yes -o ConnectTimeout=60 "$mac" "$@"; }
mkdir -p "$shots"

say "is the Mac free?"
if ! why="$("$here/mac-tool.sh")"; then
  echo "$why"
  exit 69
fi
echo "   $why"

bind="${TEST_HOST_BIND:-$(tailscale ip -4 | head -1)}"
[ -n "$bind" ] || fail "no Tailscale address on this machine"
home="/tmp/lumen-mac-check-home"
mac_home="$(on_mac 'echo $HOME')"
lumen="$mac_home/$mac_dir/target/release/lumen"
keys="$mac_home/$mac_dir/target/mac-check-keys"
awake=""
host_up=""
pid=""

cleanup() {
  [ -z "$pid" ] || on_mac "kill $pid" >/dev/null 2>&1 || true
  on_mac "rm -rf '$home'" >/dev/null 2>&1 || true
  [ -z "$awake" ] || kill "$awake" 2>/dev/null || true
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT

say "copying the source to $mac:$mac_dir and building lumen there"
on_mac "mkdir -p '$mac_dir'"
rsync -a --delete --exclude /target --exclude /ref --exclude /.git --exclude /.runner \
  --exclude /scripts/test-host/state --exclude /ios/build --exclude /android/build "$root/" "$mac:$mac_dir/"
on_mac "cd '$mac_dir' && caffeinate -i ~/.cargo/bin/cargo build -q --release --locked --no-default-features -p lumen-app &&
  swiftc -O -o target/mac-check-keys scripts/mac-check/keys.swift" || fail "the build on $mac failed"

say "keeping the Mac awake with its screen on"
ssh -o BatchMode=yes "$mac" "caffeinate -dimsu -t 900" &
awake=$!

say "starting the Test host on $bind:$TEST_HOST_PORT"
if docker container inspect "$TEST_HOST_NAME" >/dev/null 2>&1; then
  "$here/test-host/down.sh" >/dev/null
fi
TEST_HOST_BIND="$bind" "$here/test-host/up.sh" >/dev/null
host_up=1
on_mac "curl -fs -m 8 -o /dev/null http://$bind:$TEST_HOST_PORT/serverinfo" ||
  fail "the Mac cannot reach the Test host at $bind:$TEST_HOST_PORT (docs/iphone.md: opening the ports to Tailscale)"
address="$bind:$TEST_HOST_PORT"

say "pairing a fresh Client identity in a throwaway HOME on the Mac"
conf="$home/Library/Application Support/lumen"
on_mac "rm -rf '$home' && mkdir -p '$conf' && printf '[settings]\ninput_grab = \"always\"\n' >'$conf/lumen.toml'"
pin="$(shuf -i 1000-9999 -n 1)"
on_mac "HOME='$home' LUMEN_PAIR_PIN=$pin $lumen live-check $address --config '$conf' --seconds 3 --no-audio" \
  >"$out/pair.log" 2>&1 &
client=$!
"$here/test-host/pin.sh" "$pin" >/dev/null || fail "the Test host did not take the PIN"
wait "$client" || { cat "$out/pair.log" >&2; fail "pairing or the first Stream failed on the Mac"; }
on_mac "grep -q 'input_grab = \"always\"' '$conf/lumen.toml'" ||
  fail "lumen.toml lost the input_grab setting while pairing"

# The app window, started over ssh; it is quit by the pid kept here, never by name, so a lumen the person
# runs is never touched.
app="$lumen"
front() { on_mac "osascript -e 'tell application \"System Events\" to get unix id of first process whose frontmost is true'"; }
to_front() {
  on_mac "osascript -e 'tell application \"System Events\" to set frontmost of (first process whose unix id is $1) to true'" >/dev/null
}
shot() { on_mac "screencapture -x /tmp/lumen-mac-check.png" && scp -q "$mac:/tmp/lumen-mac-check.png" "$shots/$1.png"; echo "   shot $shots/$1.png"; }

say "the Host list"
pid="$(on_mac "cd '$home' && HOME='$home' nohup '$app' </dev/null >'$home/list.log' 2>&1 & echo \$!")"
sleep 6
to_front "$pid" || fail "lumen's Host list did not open (log: $home/list.log on the Mac)"
sleep 1
shot host-list
on_mac "kill $pid" || true
pid=""
sleep 2

say "a Stream"
pid="$(on_mac "cd '$home' && HOME='$home' LUMEN_LOG=info nohup '$app' connect $address </dev/null >'$home/stream.log' 2>&1 & echo \$!")"
sleep 10
to_front "$pid" || fail "lumen's Stream window did not open"
sleep 2
shot stream
since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
# macOS virtual key codes: A 0, Cmd 55, Tab 48, Ctrl 59, Esc 53.
on_mac "$keys tap:0 wait:300 tap:55 wait:300 down:55 tap:48 wait:200 up:55 wait:300 down:59 tap:53 up:59 wait:500"
after_tab="$(front)"
shot stream-after-keys
on_mac "kill $pid" || true
lumen_pid="$pid"
pid=""

log="$(docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 | grep -o 'keyCode \[[0-9A-F]*\]' | sort -u)"
printf '%s\n' "$log" >"$out/host-keys.txt"
ok=1
for want in 8041:A 805B:Super 8009:Tab 80A2:Ctrl 801B:Esc; do
  if printf '%s\n' "$log" | grep -q "keyCode \[${want%%:*}\]"; then
    echo "   the Host got ${want#*:}"
  else
    echo "   the Host never got ${want#*:} (${want%%:*})"
    ok=0
  fi
done
if [ "$after_tab" = "$lumen_pid" ]; then
  echo "   lumen stayed the front app through Cmd+Tab"
else
  echo "   Cmd+Tab switched the Mac to another app (front pid $after_tab, lumen $lumen_pid)"
  ok=0
fi
[ "$ok" = 1 ] || fail "keys did not reach the Host as they should (Host log: $out/host-keys.txt)"
say "mac-check: OK"
