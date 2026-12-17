#!/usr/bin/env bash
# Live check of lumen's app window on Linux (Wayland), with no person at the keyboard: the "This desktop, at the
# keyboard" group of docs/checks.md (F10, F13, F40a, F41, F52), in a headless sway of its own, so nothing opens on
# the person's screen and no key reaches their desktop. It is never part of the test gate.
#
# Usage: scripts/desktop-check.sh
#
# What it does:
#   1. Starts sway headless (1920x1080) in a runtime folder of its own, with three shortcuts of its own:
#      Super+T, Alt+Tab and Super+Esc each touch a marker file when sway acts on them.
#   2. Builds lumen, starts its own Test host (debug log) and pairs a fresh Client identity in a throwaway
#      config folder. lumen.toml there sets Input grab to Always and sound off.
#   3. First Stream: a screenshot at 4 s (the one-time hint naming the Key combo prefix must show), then the
#      stats Key combo (prefix + S) three times with a screenshot after each: the short line, the Full overlay,
#      then nothing. Then keys from scripts/desktop-check/vkbd.py, a virtual keyboard with the standard keymap:
#      A, Super+T, Alt+Tab, Super+Esc. With the grab on, no marker may appear, and the Host's debug log must
#      show A, Super (LeftSuper), Tab with Alt held, and Esc.
#      Then the mouse from scripts/desktop-check/vpointer.py, one virtual pointer made before the Stream and put
#      on the window: relative motion, a left click and a wheel scroll. With Input grab on (the pointer locked),
#      the Host's debug log must show relative mouse moves, a left button down and up, and a scroll.
#   4. Second Stream: a screenshot at 4 s, where the hint must not show.
#   5. X11: a third Stream with no Wayland display, so lumen opens its window through sway's Xwayland and grabs
#      the keys with XGrabKeyboard. The same keys must reach the Host, and lumen must log no grab failure.
#   6. Quits lumen and sway and stops the Test host.
#
# Exit status 0 when every step passed, 1 otherwise. Screenshots and logs go to target/desktop-check/.
#
# Needs: sway (with Xwayland), grim, ImageMagick (magick), xkbcli, uv (for pywayland), docker. Limits: a headless
# sway, not the person's Hyprland; X11 runs under Xwayland, not a whole X session.
#
# Settings (environment):
#   TEST_HOST_PORT   the Test host's base port (default 63989, apart from other checks' Test hosts)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/desktop-check"
export TEST_HOST_NAME=lumen-test-host-desk
export TEST_HOST_PORT="${TEST_HOST_PORT:-63989}"
export TEST_HOST_LOG_LEVEL=debug

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
for tool in sway grim magick xkbcli uv docker; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done

mkdir -p "$out"
# sway's runtime folder (its Wayland socket) and lumen's config, both fresh each run (a kept config would
# remember that the hint was shown); mktemp makes the folder private to this user.
run="$(mktemp -d -t lumen-desktop-check.XXXXXX)"
cfg="$run/cfg"
mkdir -p "$cfg/lumen"
sway_pid=""
lumen_pid=""
host_up=""
pointer_pid=""
cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
  [ -z "$pointer_pid" ] || kill "$pointer_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  rm -rf -- "$run"
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# Everything below talks to the nested sway only: its own runtime folder, never the person's.
export XDG_RUNTIME_DIR="$run"
export WAYLAND_DISPLAY=wayland-1
export VKBD_NESTED_OK=1
unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE
export XDG_CONFIG_HOME="$cfg"

say "building lumen"
(cd "$root" && cargo build -q --release --locked -p lumen-app)
lumen="$root/target/release/lumen"

say "starting a headless sway"
cat >"$out/sway.conf" <<EOF
output HEADLESS-1 resolution 1920x1080
default_border none
seat * shortcuts_inhibitor enable
bindsym Mod4+t exec touch $out/marker-super-t
bindsym Mod1+Tab exec touch $out/marker-alt-tab
bindsym Mod4+Escape exec touch $out/marker-super-esc
xwayland enable
exec sh -c 'echo "\$DISPLAY" >$run/x11-display'
EOF
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$out/sway.conf" >"$out/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
[ -S "$run/wayland-1" ] || fail "sway did not start (log: $out/sway.log)"

# One virtual pointer for the whole run, made before any window opens so lumen's window gets a wl_pointer, and
# put in the middle of the screen, which is on lumen's window: sway tiles the one window over the whole screen. Steps go in through a pipe (pointer, below).
mkfifo "$run/pointer"
timeout 900 uv run -q --no-project --with pywayland python -I "$here/desktop-check/vpointer.py" warp:960,540 \
  <"$run/pointer" >"$out/vpointer.log" 2>&1 &
pointer_pid=$!
exec 7>"$run/pointer"
for _ in $(seq 1 100); do grep -q ready "$out/vpointer.log" && break; sleep 0.2; done
grep -q ready "$out/vpointer.log" || fail "the virtual pointer did not start (log: $out/vpointer.log)"

say "starting the Test host on port $TEST_HOST_PORT"
if docker container inspect "$TEST_HOST_NAME" >/dev/null 2>&1; then
  "$here/test-host/down.sh" >/dev/null
fi
"$here/test-host/up.sh" >/dev/null
host_up=1
address="127.0.0.1:$TEST_HOST_PORT"

say "pairing a fresh Client identity"
printf '[settings]\ninput_grab = "always"\naudio = false\n' >"$cfg/lumen/lumen.toml"
pin="$(shuf -i 1000-9999 -n 1)"
LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio \
  >"$out/pair.log" 2>&1 &
client=$!
"$here/test-host/pin.sh" "$pin" >/dev/null || fail "the Test host did not take the PIN"
wait "$client" || fail "pairing or the first Stream failed (log: $out/pair.log)"
grep -q 'input_grab = "always"' "$cfg/lumen/lumen.toml" || fail "lumen.toml lost the input_grab setting"

keys() { timeout 60 uv run -q --no-project --with pywayland python -I "$here/desktop-check/vkbd.py" "$@"; }
shot() { grim "$out/$1.png"; }
# Root-mean-square difference of one region in two screenshots, 0 (same) to 1.
differs() {
  magick "$out/$1.png" -crop "$3" +repage "$out/crop-a.png"
  magick "$out/$2.png" -crop "$3" +repage "$out/crop-b.png"
  # compare exits 1 when the pictures differ, which is an answer here, not an error.
  { magick compare -metric RMSE "$out/crop-a.png" "$out/crop-b.png" null: 2>&1 || true; } |
    sed -n 's/.*(\([0-9.e-]*\)).*/\1/p'
}
stream() {
  LUMEN_LOG=info "$lumen" connect "$address" >"$out/$1.log" 2>&1 &
  lumen_pid=$!
}
ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }
above() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }' && echo 1 || echo 0; }

say "first Stream"
stream stream1
sleep 4
shot hint-first
grep -q 'prefix_hint_shown = true' "$cfg/lumen/lumen.toml" && seen=1 || seen=0
check "$seen" "the first Stream marked the Key combo hint as shown"
sleep 6 # the hint shows for 8 s
shot stats-0
# KEY_LEFTCTRL 29, KEY_LEFTALT 56, KEY_LEFTSHIFT 42, KEY_S 31: the stats Key combo.
for n in 1 2 3; do
  keys down:29 down:56 down:42 tap:31 up:42 up:56 up:29 wait:1500
  shot "stats-$n"
done
corner=420x300+0+0
check "$(above "$(differs stats-0 stats-1 $corner)" 0.02)" "stats combo 1: an overlay shows"
check "$(above "$(differs stats-1 stats-2 $corner)" 0.02)" "stats combo 2: the overlay changes (Full)"
check "$(above 0.02 "$(differs stats-0 stats-3 $corner)")" "stats combo 3: the overlay is gone"

# The keys A, Super+T, Alt+Tab and Super+Esc, and what sway and the Host made of them. $1 names the run in the
# pass lines ("" for Wayland, "X11: " for the X11 run) and the file the Host's key packets go to.
key_part() {
  local tag="$1" file="$out/host-keys$2.txt" since
  rm -f "$out"/marker-*
  since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
  # KEY_A 30, KEY_LEFTMETA 125, KEY_T 20, KEY_TAB 15, KEY_ESC 1.
  keys tap:30 wait:300 down:125 tap:20 up:125 wait:300 down:56 tap:15 up:56 wait:300 down:125 tap:1 up:125 wait:800
  docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 | grep -A4 -- '--begin keyboard packet--' |
    grep -E 'keyAction|keyCode|modifiers' | paste - - - >"$file" || true
  for marker in super-t alt-tab super-esc; do
    [ ! -e "$out/marker-$marker" ] && kept=1 || kept=0
    check "$kept" "${tag}with Input grab on, sway did not act on ${marker}"
  done
  got() { grep -q "keyAction \[00000003\].*keyCode \[$1\].*modifiers \[$2\]" "$file" && echo 1 || echo 0; }
  check "$(got 8041 00)" "${tag}the Host got A"
  check "$(got 805B '[0-9A-F]*')" "${tag}the Host got Super (LeftSuper)"
  check "$(got 8054 08)" "${tag}the Host got T with Super held"
  check "$(got 8009 04)" "${tag}the Host got Tab with Alt held"
  check "$(got 801B '[0-9A-F]*')" "${tag}the Host got Esc"
}
key_part "" ""

# Steps for the virtual pointer; returns once it has run them (it prints "done" per line).
pointer() {
  local before n
  before="$(grep -c '^done' "$out/vpointer.log" || true)"
  echo "$*" >&7
  for _ in $(seq 1 150); do
    n="$(grep -c '^done' "$out/vpointer.log" || true)"
    [ "$n" -gt "$before" ] && return 0
    sleep 0.2
  done
  echo "   (the virtual pointer did not answer; log: $out/vpointer.log)"
}
# vkbd.py's keyboard goes when it ends, and with no keyboard on the seat the window loses keyboard focus, so
# lumen rightly lets go of Input grab. A desk always has a keyboard: keep one there while the pointer runs.
keys wait:10000 &
holder=$!
sleep 1.5
since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
# 40 right and 30 up in steps, a left click (BTN_LEFT 272), then two wheel notches down.
pointer move:10,0 move:10,0 move:10,0 move:10,-10 move:0,-10 move:0,-10 wait:300 click:272 wait:300 scroll:2 wait:800
wait "$holder" || true
docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 |
  grep -A3 -E -- '--begin (relative mouse move|mouse button|mouse scroll) packet--' |
  grep -E 'begin|deltaX|deltaY|action|button|scrollAmt1' >"$out/host-mouse.txt" || true
sum() { sed -n "s/^$1 \[\(-\{0,1\}[0-9]*\)\]/\1/p" "$out/host-mouse.txt" | awk '{ s += $1 } END { print s + 0 }'; }
dx="$(sum deltaX)"
dy="$(sum deltaY)"
grep -q 'begin relative mouse move' "$out/host-mouse.txt" && moved=1 || moved=0
check "$moved" "with Input grab on, the Host got relative mouse moves (sum $dx, $dy)"
# A virtual pointer has no acceleration, so the Host must get exactly what was sent.
[ "$dx" = 40 ] && [ "$dy" = -30 ] && exact=1 || exact=0
check "$exact" "the moves add up to 40 right and 30 up, as sent (got $dx, $dy)"
# action is the packet's magic: 0x08 button down, 0x09 button up; button 1 is the left button.
grep -A1 -E 'action \[0*8\]' "$out/host-mouse.txt" | grep -q -E 'button \[0*1\]' && down=1 || down=0
grep -A1 -E 'action \[0*9\]' "$out/host-mouse.txt" | grep -q -E 'button \[0*1\]' && up=1 || up=0
check "$down" "the Host got the left button down"
check "$up" "the Host got the left button up"
scroll="$(sum scrollAmt1)"
check "$(above 0 "$scroll")" "the Host got the scroll down (scrollAmt1 sum $scroll < 0)"
kill "$lumen_pid"
wait "$lumen_pid" 2>/dev/null || true
lumen_pid=""

say "second Stream"
stream stream2
sleep 4
shot hint-second
kill "$lumen_pid"
wait "$lumen_pid" 2>/dev/null || true
lumen_pid=""
check "$(above "$(differs hint-first hint-second 560x60+680+10)" 0.02)" \
  "the hint showed in the first Stream and not in the second"

say "X11 Stream (Xwayland)"
x11_display="$(cat "$run/x11-display" 2>/dev/null || true)"
if [ -z "$x11_display" ]; then
  check 0 "X11: sway started Xwayland (no DISPLAY; is sway built with Xwayland?)"
else
  # No Wayland display, so winit opens lumen's window on X11 and the grab is XGrabKeyboard.
  env -u WAYLAND_DISPLAY LUMEN_LOG=info DISPLAY="$x11_display" "$lumen" connect "$address" >"$out/stream-x11.log" 2>&1 &
  lumen_pid=$!
  sleep 6
  shot x11
  grep -q 'winit::platform_impl::linux::x11' "$out/stream-x11.log" && x11=1 || x11=0
  check "$x11" "X11: lumen opened its window through X11 (winit's x11 backend in its log)"
  key_part "X11: " "-x11"
  grep -q 'system-key grab' "$out/stream-x11.log" && failed=1 || failed=0
  check "$((1 - failed))" "X11: lumen logged no system-key grab failure"
  kill "$lumen_pid"
  wait "$lumen_pid" 2>/dev/null || true
  lumen_pid=""
fi
exec 7>&-

[ "$ok" = 1 ] || fail "some steps failed; screenshots and logs in $out"
say "desktop-check: OK"
