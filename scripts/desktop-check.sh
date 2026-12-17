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
#   4. Second Stream: a screenshot at 4 s, where the hint must not show.
#   5. Quits lumen and sway and stops the Test host.
#
# Exit status 0 when every step passed, 1 otherwise. Screenshots and logs go to target/desktop-check/.
#
# Needs: sway, grim, ImageMagick (magick), xkbcli, uv (for pywayland), docker. Limits: a headless sway, not the
# person's Hyprland; X11's grab and the mouse are not covered (wlrctl's virtual pointer never reached the
# window in T75's runs).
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
cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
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
EOF
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$out/sway.conf" >"$out/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
[ -S "$run/wayland-1" ] || fail "sway did not start (log: $out/sway.log)"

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

rm -f "$out"/marker-*
since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
# KEY_A 30, KEY_LEFTMETA 125, KEY_T 20, KEY_TAB 15, KEY_ESC 1.
keys tap:30 wait:300 down:125 tap:20 up:125 wait:300 down:56 tap:15 up:56 wait:300 down:125 tap:1 up:125 wait:800
docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 | grep -A4 -- '--begin keyboard packet--' |
  grep -E 'keyAction|keyCode|modifiers' | paste - - - >"$out/host-keys.txt" || true
for marker in super-t alt-tab super-esc; do
  [ ! -e "$out/marker-$marker" ] && kept=1 || kept=0
  check "$kept" "with Input grab on, sway did not act on ${marker}"
done
got() { grep -q "keyAction \[00000003\].*keyCode \[$1\].*modifiers \[$2\]" "$out/host-keys.txt" && echo 1 || echo 0; }
check "$(got 8041 00)" "the Host got A"
check "$(got 805B '[0-9A-F]*')" "the Host got Super (LeftSuper)"
check "$(got 8054 08)" "the Host got T with Super held"
check "$(got 8009 04)" "the Host got Tab with Alt held"
check "$(got 801B '[0-9A-F]*')" "the Host got Esc"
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

[ "$ok" = 1 ] || fail "some steps failed; screenshots and logs in $out"
say "desktop-check: OK"
