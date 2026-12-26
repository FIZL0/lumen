#!/usr/bin/env bash
# B100, live: the UI lab's Phone layout in a headless sway streams from a Test host with a 1280x1024 desktop; the
# window turns (393x852, then 1920x884 fullscreen, and back) and the Host's pointer is read before and after.
# Usage: HOST_AT=290,209 turn-live.sh LUMEN_BINARY OUT_DIR   (HOST_AT: the Test host on the Host list;
# without it, only a picture of that list.) Needs sway, grim, jq, uv, docker. Nothing opens on the person's desktop.
set -euo pipefail
lumen="$(readlink -f "$1")"
mkdir -p "$2"
out="$(readlink -f "$2")"
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/scripts"
run="$(mktemp -d "${XDG_RUNTIME_DIR:?}/lumen-b100.XXXX")"
export TEST_HOST_NAME=lumen-test-host-b100 TEST_HOST_PORT=28989 TEST_HOST_RES=1280x1024 TEST_HOST_LOG_LEVEL=debug
# shellcheck disable=SC1091
. "$here/desktop-check/session.sh"
host_up="" sway_pid="" app_pid=""
finish() {
  [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  [ -z "$host_up" ] || "$here/test-host/down.sh" --purge
  rm -rf "${run:?}"
}
trap finish EXIT

nested_env
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" ALSA_CONFIG_PATH=/dev/null VPOINTER_LAYOUT=1920x884
start_sway "output HEADLESS-1 resolution 1920x884
for_window [title=\"UI lab\"] floating enable
for_window [title=\"phone layout\"] move absolute position 100 10"
start_device vpointer warp:1800,800
start_host
docker exec -u 0 "$TEST_HOST_NAME" sh -c 'apt-get update -qq && apt-get install -y -qq xdotool' >"$out/apt.log" 2>&1
pair_fresh "audio = false
discover_lan = false
discover_tailscale = false"
mkdir -p "$cfg/lumen-lab"
mv "$cfg/lumen" "$cfg/lumen-lab/app"
echo 'layout = "phone"' >"$cfg/lumen-lab/lab.toml"
LUMEN_LOG=info "$lumen" --lab >"$out/lumen.log" 2>&1 &
app_pid=$!
sleep 6

sock="$(ls "$run"/sway-ipc.*.sock)"
shot() { grim "$out/$1.png"; }
pointer() { docker exec -e DISPLAY=:99 "$TEST_HOST_NAME" xdotool getmouselocation 2>/dev/null | cut -d' ' -f1,2; }
packets() { docker logs "$TEST_HOST_NAME" 2>&1 | grep -c -E -- '--begin (absolute|relative) mouse move packet--' || true; }
look() { shot "$1"; echo "$1: Host's pointer $(pointer), mouse packets $(packets), $(grep -o 'setting up the Stream.*' "$out/lumen.log" | tail -n1)"; }
turn() { swaymsg -s "$sock" "[title=\"phone layout\"] fullscreen $1" >/dev/null; sleep 8; }

shot hosts
[ -n "${HOST_AT:-}" ] || exit 0
feed vpointer "warp:$HOST_AT click:272"
sleep 8
look 0-start
# One short swipe to the right and up: far from the corner, where the bug would not show.
feed vpointer "warp:200,500 down:272 warp:208,496 wait:100 warp:216,492 wait:100 warp:224,488 wait:100 warp:232,484 wait:100 up:272 wait:700"
look 1-upright
turn enable
look 2-sideways
turn disable
look 3-upright-again
