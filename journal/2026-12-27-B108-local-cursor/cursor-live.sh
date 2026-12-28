#!/usr/bin/env bash
# B108, live: does the local cursor show over a Stream from the Test host? Each spot reads lumen's last cursor request
# to the nested sway (WAYLAND_DEBUG), and keeps a screenshot, with the local cursor in it, and a crop around the pointer.
# The Host's desktop is 1280x1024 and the window 1920x1080, so it is black left of x 285 and from x 1635. With
# RESOLUTION=1280x1024 (the default) that is the window beside the picture; with follow-window, the Host's black bars.
# Usage: [RESOLUTION=follow-window] cursor-live.sh LUMEN_BINARY OUT_DIR   Needs sway, grim, magick, uv, docker. Nothing opens on the person's desktop.
# Exit status 0 when every spot is as wanted.
set -euo pipefail
lumen="$(readlink -f "$1")"
mkdir -p "$2"
out="$(readlink -f "$2")"
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/scripts"
run="$(mktemp -d "${XDG_RUNTIME_DIR:?}/lumen-b108.XXXX")"
export TEST_HOST_NAME=lumen-test-host-b108 TEST_HOST_PORT=28789 TEST_HOST_RES=1280x1024 TEST_HOST_LOG_LEVEL=debug
# shellcheck disable=SC1091
. "$here/desktop-check/session.sh"
need sway grim magick uv docker
host_up="" sway_pid="" app_pid="" bad=0
finish() {
  [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  [ -z "$host_up" ] || "$here/test-host/down.sh"
  rm -rf "${run:?}"
}
trap finish EXIT
pixels() { # pixels A B X Y: how many pixels differ in the 60x60 around X,Y
  local crop="60x60+$(($3 > 30 ? $3 - 30 : 0))+$(($4 > 30 ? $4 - 30 : 0))"
  { magick compare -metric AE -fuzz 8% "$out/$1.png[$crop]" "$out/$2.png[$crop]" null: 2>&1 || true; } | cut -d' ' -f1 | cut -d. -f1
}
spot() { # spot NAME X Y shown|hidden
  local last is
  grim "$out/$1.png"
  magick "$out/$1.png" -crop "80x80+$(($2 > 40 ? $2 - 40 : 0))+$(($3 > 40 ? $3 - 40 : 0))" +repage -scale 300% "$out/crop-$1.png"
  # The last thing lumen asked of the compositor: no cursor (set_cursor with nil), or one.
  last="$(grep -a -E -- '-> *(wl_pointer.*set_cursor\(|wp_cursor_shape_device_v1.*set_shape\()' "$out/lumen.log" | tail -n1 || true)"
  case "$last" in
    "") is=unknown ;;
    *set_cursor*nil*) is=hidden ;;
    *) is=shown ;;
  esac
  if [ "$is" = "$4" ]; then echo "pass: $1: local cursor $is"; else echo "FAIL: $1: local cursor $is, want $4"; bad=1; fi
}
combo() { feed vkbd "key:ctrl+alt+shift+$1"; sleep 1; }

nested_env
# sway draws the cursor itself, so every screenshot has it (a headless hardware cursor gets lost in them).
export WLR_NO_HARDWARE_CURSORS=1
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" ALSA_CONFIG_PATH=/dev/null
start_sway
start_device vpointer warp:960,540
start_device vkbd -
start_host
pair_fresh "audio = false
resolution = \"${RESOLUTION:-1280x1024}\"
input_grab = \"off\"
discover_lan = false
discover_tailscale = false"
WAYLAND_DEBUG=client "$lumen" >"$out/lumen.log" 2>&1 &
app_pid=$!
sleep 5
feed vpointer "warp:850,114 wait:200"
spot 01-host-list 850 114 shown
feed vpointer "click:272"
for _ in $(seq 1 60); do grep -q 'prefix_hint_shown = true' "$cfg/lumen/lumen.toml" && break; sleep 0.25; done
sleep 1.5
spot 02-stream-pointer-not-moved 850 114 hidden
feed vpointer "warp:960,35 wait:200"
spot 03-over-the-hint 960 35 shown
sleep 9
spot 04-hint-gone-pointer-not-moved 960 35 hidden
feed vpointer "warp:1200,800 wait:800"
spot 05-over-the-picture 1200 800 hidden
feed vpointer "warp:700,900 wait:800"
grim "$out/host-pointer-away.png"
n="$(pixels 05-over-the-picture host-pointer-away 1200 800)"
[ "$n" -gt 10 ] && echo "pass: the Host draws its own pointer into the picture ($n px)" || { echo "FAIL: no Host pointer in the picture"; bad=1; }
feed vpointer "warp:100,800 wait:300"
spot 06-over-a-black-bar 100 800 shown
feed vpointer "warp:960,540 wait:300"
feed vkbd down:ctrl; feed vkbd down:alt; feed vkbd down:shift
sleep 1.2
spot 07-over-the-cheat-sheet 960 540 shown
feed vkbd up:shift; feed vkbd up:alt; feed vkbd up:ctrl
sleep 0.6
spot 08-cheat-sheet-gone 960 540 hidden
combo z
spot 09-input-grab-on 960 540 hidden
combo z
spot 10-input-grab-off-over-the-picture 960 540 hidden
feed vpointer "warp:700,560 wait:800"
spot 10b-moved-over-the-hosts-terminal 700 560 hidden
feed vpointer "warp:100,800 wait:300"
spot 11-input-grab-off-over-a-black-bar 100 800 shown
combo z
spot 12-input-grab-on-over-a-black-bar 100 800 hidden
combo z
spot 13-input-grab-off-again 100 800 shown
combo s
feed vpointer "warp:16,16 wait:300"
spot 14-over-the-stats 16 16 shown
feed vpointer "warp:960,900 wait:300"
spot 15-back-over-the-picture 960 900 hidden
# The Host stops answering: the picture stands still until it is back.
docker pause "$TEST_HOST_NAME" >/dev/null
sleep 7
spot 15b-host-stopped 960 900 shown
docker unpause "$TEST_HOST_NAME" >/dev/null
sleep 12
spot 15c-host-back 960 900 hidden
combo q
sleep 3
spot 16-stream-ended 960 900 shown
exit "$bad"
