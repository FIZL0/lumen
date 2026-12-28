#!/usr/bin/env bash
# B109, live: holds the left mouse button on a Stream from the Test host, takes the focus from lumen's window (another
# sway workspace), and prints the mouse button packets the Host got at each step (action 8: press, 9: release).
# Usage: focus-live.sh LUMEN_BINARY OUT_DIR   Needs sway, grim, uv, docker. Nothing opens on the person's desktop.
set -euo pipefail
lumen="$(readlink -f "$1")"
mkdir -p "$2"
out="$(readlink -f "$2")"
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/scripts"
run="$(mktemp -d "${XDG_RUNTIME_DIR:?}/lumen-b109.XXXX")"
export TEST_HOST_NAME=lumen-test-host-b109 TEST_HOST_PORT=28989 TEST_HOST_LOG_LEVEL=debug
# shellcheck disable=SC1091
. "$here/desktop-check/session.sh"
host_up="" sway_pid="" app_pid=""
finish() {
  [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  [ -z "$host_up" ] || "$here/test-host/down.sh"
  rm -rf "${run:?}"
}
trap finish EXIT
focus() { swaymsg -s "$(echo "$run"/sway-ipc.*.sock)" workspace "$1" >/dev/null; sleep 1; }
buttons() {
  echo "== $1:"
  docker logs "$TEST_HOST_NAME" 2>&1 | grep -A2 'begin mouse button packet' | grep -E 'action|button \[' || echo "none"
}

nested_env
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" ALSA_CONFIG_PATH=/dev/null
start_sway
start_device vpointer warp:960,540
start_device vkbd - # without a keyboard no window has the focus, so none loses it
start_host
pair_fresh "audio = false
discover_lan = false
discover_tailscale = false"
"$lumen" >"$out/lumen.log" 2>&1 &
app_pid=$!
sleep 5
grim "$out/1-hosts.png"
feed vpointer "warp:${HOST_AT:-850,114} wait:80 click:272"
sleep 10
grim "$out/2-stream.png"
feed vpointer "warp:1000,600"
buttons "before the press"
feed vpointer down:272
sleep 1
buttons "button held"
focus 2
buttons "focus lost, button still held"
feed vpointer up:272
focus 1
buttons "button let go, focus back"
