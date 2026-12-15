#!/usr/bin/env bash
# T57: the busy-computer restart (F54a) in the app window, against the virtual test host.
# Usage: restart-window.sh <repo> <workdir>
# Starts its own Test host (lumen-test-host-t57, base port 62989), pairs a fresh identity in <workdir>/xdg/lumen,
# runs `lumen connect` in a headless sway on its own Wayland socket, starves lumen on one CPU for BUSY s, and takes
# screenshots before, during the restart, and after. Everything is stopped at the end.
set -euo pipefail
repo="$1"
work="$2"
busy="${BUSY:-6}"
export TEST_HOST_NAME=lumen-test-host-t57
export TEST_HOST_PORT=62989
lumen="$repo/target/release/lumen"
tag="lumen-t57-$$"
mkdir -p "$work/xdg/lumen" "$work/run" "$work/shots"
chmod 700 "$work/run"
say() { echo "t57: $(date +%T.%N | cut -c1-12) $*"; }

sway_pid=""
lumen_pid=""
cleanup() {
  systemctl --user stop "$tag-busy.scope" "$tag-lumen.scope" 2>/dev/null || true
  [ -n "$sway_pid" ] && kill "$sway_pid" 2>/dev/null || true
  "$repo/scripts/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT

"$repo/scripts/test-host/up.sh"

# Pair with a fresh identity (the PIN is never printed).
pin="$(shuf -i 1000-9999 -n 1)"
LUMEN_PAIR_PIN="$pin" "$lumen" live-check "127.0.0.1:$TEST_HOST_PORT" --config "$work/xdg/lumen" --seconds 3 \
  --no-audio >"$work/pair.out" 2>"$work/pair.log" &
pair_pid=$!
"$repo/scripts/test-host/pin.sh" "$pin" lumen >/dev/null
wait "$pair_pid"
say "paired; live-check: $(tail -1 "$work/pair.out")"
# Fixed Stream size and no sound, so the window's look is the same each run and nothing plays here.
printf 'resolution = "1280x720"\nfps = 30\naudio = false\n' >>"$work/xdg/lumen/lumen.toml"

# A headless sway on its own Wayland socket: nothing shows on this desktop.
printf 'output HEADLESS-1 resolution 1280x720\ndefault_border none\n' >"$work/sway.conf"
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE XDG_RUNTIME_DIR="$work/run" \
  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 1 50); do
  sock="$(ls "$work/run" | grep '^wayland-[0-9]*$' | head -1 || true)"
  [ -n "$sock" ] && break
  sleep 0.2
done
[ -n "$sock" ] || { cat "$work/sway.log"; exit 1; }
say "sway on $sock"
shot() { XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$sock" grim "$work/shots/$1.png"; say "screenshot $1.png"; }

systemd-run --user --scope -q --unit="$tag-lumen" -p CPUWeight=100 \
  env -u DISPLAY XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$sock" XDG_CONFIG_HOME="$work/xdg" LUMEN_LOG=info \
  "$lumen" connect "127.0.0.1:$TEST_HOST_PORT" >"$work/lumen.out" 2>"$work/lumen.log" &
lumen_pid=$!
sleep 10
shot 1-before

cpu=$(($(nproc) - 1))
pin_lumen() {
  local task
  for task in /proc/"$lumen_pid"/task/*; do
    taskset -cp "$1" "${task##*/}" >/dev/null 2>&1 || true
  done
  taskset -cp "$1" "$lumen_pid" >/dev/null
}
say "busy stretch: $busy s, all of lumen on CPU $cpu with CPU weight 1 beside 20 busy loops"
systemctl --user set-property --runtime "$tag-lumen.scope" CPUWeight=1
pin_lumen "$cpu"
systemd-run --user --scope -q --unit="$tag-busy" -p CPUWeight=10000 \
  taskset -c "$cpu" sh -c 'for i in $(seq 1 20); do (while :; do :; done) & done; wait' &
busy_pid=$!
sleep "$busy"
systemctl --user stop "$tag-busy.scope"
wait "$busy_pid" 2>/dev/null || true
pin_lumen "0-$cpu"
systemctl --user set-property --runtime "$tag-lumen.scope" CPUWeight=100
say "busy stretch over"
# Screenshots as fast as grim goes for about 8 s: the "starting it again" status shows only until the new
# Stream's first picture, about half a second.
for i in $(seq -w 1 80); do
  shot "2-after-$i"
  sleep 0.05
done
sleep 6
shot 3-back
kill -0 "$lumen_pid" && say "lumen still runs"
kill "$lumen_pid" 2>/dev/null || true
wait "$lumen_pid" 2>/dev/null || true
say "done"
