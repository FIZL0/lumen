#!/usr/bin/env bash
# Live check of a network drop during a Stream, in lumen's real window (T165): the Stream must go on or reconnect.
# It is never part of the test gate, and the person's own network is not touched.
#
# Usage: scripts/network-drop-check.sh
#
# What it does:
#   1. Starts scripts/app-user.sh (headless sway, its own Test host), and in lumen's network namespace a virtual
#      Ethernet cable to a router (scripts/network-drop-check/router.py) that leads to the Test host.
#   2. Opens a second lumen window that streams over that cable: `lumen connect`, with the first one's Pairing.
#   3. Takes lumen's end of the cable down during the Stream, as the OS does when Wi-Fi goes: the kernel itself
#      refuses lumen's sends. Then brings it back:
#        short    down for 2 s: the same Stream goes on
#        long     down for 8 s, and the address is gone too: the Reconnect notice, then the Stream again
#        move     down for 6 s, back with another address on the same network: the Stream comes back
#      After each one the Host's desktop gets a new colour, which must show in lumen's window: the picture is live.
#
# Exit status 0 when every step passed, 2 when the Test host crashed, hung or did not answer the first connect (run
# it again), 1 otherwise. Screenshots and logs go to target/network-drop-check/. When no first Stream starts, that
# run's logs and a screenshot stay in a no-stream-DATE-TIME folder there, which later runs leave alone.
# Not covered: a real network card and its driver, and other systems than Linux.
#
# Needs: what scripts/app-user.sh needs, and nsenter, ip, python3 (3.12 or later), ImageMagick (magick) and tesseract.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/network-drop-check"
app="$here/app-user.sh"
export TEST_HOST_PORT="${TEST_HOST_PORT:-62989}"
router_ip=10.77.0.1
log="$out/lumen.log"
host_container=lumen-test-host-app
router_pid=""
lumen_pid=""
started=""

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
for tool in nsenter ip python3 magick tesseract; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
mkdir -p "$out"

cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
  [ -z "$router_pid" ] || kill "$router_pid" 2>/dev/null || true
  [ -z "$started" ] || docker logs "$host_container" >"$out/host.log" 2>&1 || true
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
in_net() { nsenter -t "$first_pid" -U -n --preserve-credentials "$@"; }
# A Test host that crashed or hung by itself says nothing about lumen: such a run is void (exit status 2).
host_runs() {
  docker logs "$host_container" >"$out/host.log" 2>&1 || true
  if [ "$(docker container inspect -f '{{.State.Running}}' "$host_container" 2>/dev/null)" != true ] ||
    grep -E "Hang detected|Couldn't set default-sink.*Timeout" "$out/host.log" >&2; then
    echo "VOID: the Test host crashed or hung; run this again (log: $out/host.log)" >&2
    exit 2
  fi
}
# lumen's log line about a connect that failed (connect_failed in crates/lumen-app/src/shell/host_list.rs).
connect_failure() { grep "the connect failed before the first picture" "$log"; }
first_stream_or_failure() { more_than "the Stream started" 0 || connect_failure >/dev/null; }
# No first Stream: keeps this run's logs and a screenshot, says why, and ends the run. A Host that did not answer
# makes it void (exit status 2), like one that crashed.
no_first_stream() {
  local keep why
  keep="$out/no-stream-$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$keep"
  sleep 1 # lumen's alert
  "$app" shot "$keep/screen.png" >/dev/null 2>&1 || true
  docker logs "$host_container" >"$keep/host.log" 2>&1 || true
  cp "$log" "$out/router.log" "$keep/"
  why="$(connect_failure || true)"
  echo "no first Stream: ${why:-lumen logged no reason}" >&2
  echo "logs and a screenshot of this run: $keep" >&2
  host_runs
  if grep -qE "did not answer|timed out|did not accept the control connection" <<<"$why"; then
    echo "VOID: the Test host did not answer; run this again" >&2
    exit 2
  fi
  fail "no Stream"
}
# How many lines of lumen's log hold $1.
count() { grep -c -- "$1" "$log" || true; }
more_than() { [ "$(count "$1")" -gt "$2" ]; }

# The cable's lumen end, with address $1.
link_up() {
  in_net ip address replace "$1/24" dev wlan0
  in_net ip link set wlan0 up
}

started=1
"$app" start
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user"
first_pid=""
while read -r pid; do
  [ "$(readlink "/proc/$pid/exe" || true)" != "$root/target/release/lumen" ] || first_pid="$pid"
done <"/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value lumen-app-user.service)/cgroup.procs"
[ -n "$first_pid" ] || fail "lumen does not run"

say "a cable from lumen to a router that leads to the Test host"
python3 -I "$here/network-drop-check/router.py" "$first_pid" eth0 "$router_ip/24" "$TEST_HOST_PORT" >"$out/router.log" 2>&1 &
router_pid=$!
within 10 grep -q "^namespace" "$out/router.log" || fail "the router did not start (log: $out/router.log)"
in_net ip link add wlan0 type veth peer name eth0
in_net ip link set eth0 netns "$router_pid"
link_up 10.77.0.2
within 10 grep -q "^up" "$out/router.log" || fail "the router does not forward (log: $out/router.log)"

say "a second lumen window streams over the cable"
cfg="$run/cfg-drop"
cp -r "$run/cfg" "$cfg"
toml="$(<"$cfg/lumen/lumen.toml")"
printf '%s\n' "${toml//127.0.0.1:$TEST_HOST_PORT/$router_ip:$TEST_HOST_PORT}" >"$cfg/lumen/lumen.toml"
env -u DISPLAY XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 XDG_CONFIG_HOME="$cfg" ALSA_CONFIG_PATH=/dev/null \
  DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" LUMEN_LOG=debug \
  nsenter -t "$first_pid" -U -n --preserve-credentials \
  "$root/target/release/lumen" connect "$router_ip:$TEST_HOST_PORT" >"$log" 2>&1 &
lumen_pid=$!
within 30 first_stream_or_failure || true
more_than "the Stream started" 0 || no_first_stream
sleep 3
host_runs

# Gives the Host's desktop colour $1 and waits up to 15 s until it fills much of the screen.
shows() {
  docker exec -e DISPLAY=:99 "$host_container" xsetroot -solid "$1"
  within 15 colour_shows "$1" "$2"
}
colour_shows() {
  local share
  "$app" shot "$out/$2.png" >/dev/null 2>&1
  share="$(magick "$out/$2.png" -fuzz 8% -fill white -opaque "$1" -fill black +opaque white \
    -format '%[fx:mean]' info:)"
  awk -v s="$share" 'BEGIN { exit !(s > 0.08) }'
}
reconnect_notice() {
  "$app" shot "$out/$1.png" >/dev/null 2>&1
  magick "$out/$1.png" -colorspace gray -resize 200% "$out/read.png"
  tesseract "$out/read.png" - --psm 11 2>/dev/null | grep -qi "reconnecting"
}

# drop NAME SECONDS ADDRESS_AFTER COLOUR: the cable is down for SECONDS.
drop() {
  local name="$1" seconds="$2" address="$3" colour="$4" streams refused timer r
  streams="$(count "the Stream started")"
  refused="$(count "did not get to the Host")"
  say "$name: the link is down for $seconds s"
  in_net ip link set wlan0 down
  sleep "$seconds" & # bash's SECONDS counts whole seconds only, up to one short
  timer=$!
  [ "$name" = short ] || in_net ip address flush dev wlan0
  if [ "$name" != short ]; then
    within $((seconds - 1)) reconnect_notice "$name-notice" && r=1 || r=0
    check "$r" "the Reconnect notice shows while the link is down"
  fi
  wait "$timer"
  more_than "did not get to the Host" "$refused" && r=1 || r=0
  check "$r" "the kernel refused lumen's sends: $(grep "did not get to the Host" "$log" | tail -n1 | grep -o 'error=.*' || true)"
  link_up "$address"
  if [ "$name" != short ]; then
    within 30 more_than "the Stream started" "$streams" && r=1 || r=0
    check "$r" "the Stream started again by itself"
  fi
  host_runs
  shows "$colour" "$name-after" && r=1 || r=0
  check "$r" "the Host's new desktop colour shows in lumen's window"
  host_runs
  if [ "$name" = short ]; then
    sleep 6 # past the 4 s of silence after which lumen gives a Stream up
    host_runs
    more_than "the Stream started" "$streams" && r=0 || r=1
    check "$r" "the same Stream went on, with no reconnect"
  fi
  kill -0 "$lumen_pid" 2>/dev/null || fail "lumen ended (log: $log)"
}

shows '#804000' before && r=1 || r=0
check "$r" "before any drop, the Host's desktop colour shows in lumen's window"
drop short 2 10.77.0.2 '#008040'
drop long 8 10.77.0.2 '#400080'
drop move 6 10.77.0.3 '#808000'

[ "$ok" = 1 ] || host_runs
[ "$ok" = 1 ] || fail "see above (screenshots and logs: $out)"
say "all passed (screenshots and logs: $out)"
