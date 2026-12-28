#!/usr/bin/env bash
# Live check of Input grab under Hyprland with the person's own shortcuts (T164, F13): in a Stream with Input grab
# on, Super and Alt+Tab reach the Host and Hyprland does not act on them. scripts/desktop-check.sh checks the same
# under sway. It is never part of the test gate.
#
# Usage: scripts/hyprland-check.sh
#
# What it does:
#   1. Starts a private copy of the installed Hyprland, in a KWin with only a virtual screen, so nothing opens on the
#      person's screen and no key reaches their session. It loads the person's own config through
#      scripts/desktop-check/hyprland.lua: the real shortcuts, each only writing down that it fired. bwrap gives it
#      a read-only disk and no input devices, session bus or runtime folder of the person's.
#   2. Presses Super, Super+T, Alt+Tab, Super+Tab and Super+Esc with no Stream: the shortcuts must fire, or their
#      silence later would prove nothing.
#   3. Builds lumen, starts a Test host of its own, pairs a fresh Client identity, and opens a Stream with Input
#      grab set to Always. The same keys: no shortcut may fire, and the Host's debug log must show each key.
#   4. Turns Input grab off with its Key combo (Ctrl+Alt+Shift+Z): the same shortcuts must fire again.
#
# Exit status 0 when every step passed, 1 otherwise. Logs and a screenshot go to target/hyprland-check/.
#
# Needs: Hyprland with a Lua config, kwin_wayland, bwrap, grim, xkbcli, uv (for pywayland), docker.
# Limits: a private Hyprland, not the running session; a virtual keyboard, not a real one.
#
# Settings (environment):
#   TEST_HOST_PORT     the Test host's base port (default 60989, apart from other checks' Test hosts)
#   HYPRLAND_CONFIG    the config to load (default ~/.config/hypr/hyprland.lua)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/hyprland-check"
export TEST_HOST_NAME=lumen-test-host-hypr
export TEST_HOST_PORT="${TEST_HOST_PORT:-60989}"
export TEST_HOST_LOG_LEVEL=debug
person_config="${HYPRLAND_CONFIG:-$HOME/.config/hypr/hyprland.lua}"

# shellcheck source=scripts/desktop-check/session.sh
. "$here/desktop-check/session.sh"
need Hyprland kwin_wayland dbus-run-session bwrap grim xkbcli uv docker
[ -f "$person_config" ] || fail "no Hyprland config at $person_config"

mkdir -p "$out"
# Short, as the path of Hyprland's own socket in it must fit in 108 bytes.
run="$(mktemp -d -p /tmp lhc.XXXXXX)"
kwin_pid="" hypr_pid="" kbd_pid="" lumen_pid="" host_up=""
cleanup() {
  local pid
  for pid in "$lumen_pid" "$kbd_pid" "$hypr_pid" "$kwin_pid"; do
    [ -n "$pid" ] || continue
    kill "$pid" 2>/dev/null || true
    # Gone before the run folder is, or it would write there again.
    wait "$pid" 2>/dev/null || true
  done
  rm -rf -- "$run"
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT
nested_env

ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }

say "building lumen"
(cd "$root" && cargo build -q --release --locked -p lumen-app --bin lumen)
lumen="$root/target/release/lumen"

say "starting a private Hyprland with a virtual screen"
fired="$run/fired.txt"
render=()
for node in /dev/dri/renderD*; do render+=(--dev-bind "$node" "$node"); done
# Runs a program with a read-only disk, the GPU's render node as its only device, and none of the person's sockets.
boxed() {
  exec env -u DBUS_SESSION_BUS_ADDRESS -u XDG_CONFIG_HOME bwrap --die-with-parent --unshare-pid --ro-bind / / \
    --dev /dev "${render[@]}" --proc /proc --tmpfs /run --tmpfs /tmp --bind "$run" "$run" --ro-bind "$here" "$here" "$@"
}
# Hyprland opens only on a screen or in another compositor, and needs a newer xdg_wm_base than sway 1.12 has.
# KWin takes no shortcut of its own and never sees the keys: they go straight to Hyprland.
(unset WAYLAND_DISPLAY; boxed dbus-run-session kwin_wayland --virtual --width 1920 --height 1080 --socket wayland-1 \
  --no-lockscreen --no-global-shortcuts) >"$out/kwin.log" 2>&1 &
kwin_pid=$!
for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
[ -S "$run/wayland-1" ] || fail "KWin did not start (log: $out/kwin.log)"
(export HYPR_CHECK_CONFIG="$person_config" HYPR_CHECK_FIRED="$fired" HYPRLAND_NO_SD_VARS=1 HYPRLAND_NO_SD_NOTIFY=1
  boxed Hyprland --config "$here/desktop-check/hyprland.lua") >"$out/hyprland.log" 2>&1 &
hypr_pid=$!
for _ in $(seq 1 100); do
  [ -S "$run/wayland-2" ] && grep -q '^config' "$fired" 2>/dev/null && break
  kill -0 "$hypr_pid" 2>/dev/null || break
  sleep 0.2
done
[ -S "$run/wayland-2" ] || fail "Hyprland did not start (log: $out/hyprland.log)"
grep -qx 'config loaded' "$fired" || fail "the person's config did not load: $(cat "$fired")"
export WAYLAND_DISPLAY=wayland-2
: >"$out/vkbd.log"
start_device vkbd -
kbd_pid=$device_pid

# Presses Super, Super+T, Alt+Tab, Super+Tab and Super+Esc; the shortcuts Hyprland acted on go to $out/fired-$1.txt.
press_all() {
  local step
  : >"$fired"
  for step in tap:a wait:300 tap:super wait:300 key:super+t wait:300 key:alt+tab wait:300 key:super+tab wait:300 \
    key:super+esc wait:800; do
    feed vkbd "$step" || fail "the virtual keyboard stopped"
  done
  cp "$fired" "$out/fired-$1.txt"
}
# Passes when each of the person's shortcuts fired; $1 as for press_all, $2 says when, for the pass line.
all_fired() {
  local keys
  for keys in 'SUPER + T' 'ALT + TAB' 'SUPER + TAB' 'SUPER + ESCAPE' 'SUPER + SUPER_L (release)'; do
    grep -qxF "$keys" "$out/fired-$1.txt" && hit=1 || hit=0
    check "$hit" "$2, Hyprland acts on $keys"
  done
}

say "the shortcuts with no Stream"
press_all before
all_fired before "with no Stream"

say "a Stream with Input grab on"
start_host
pair_fresh 'input_grab = "always"
audio = false'
LUMEN_LOG=info "$lumen" connect "$address" >"$out/stream.log" 2>&1 &
lumen_pid=$!
sleep 6
grim "$out/stream.png"
since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
press_all grab
[ ! -s "$out/fired-grab.txt" ] && none=1 || none=0
check "$none" "with Input grab on, Hyprland acts on no shortcut (fired: $(paste -sd, "$out/fired-grab.txt"))"
docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 | grep -A4 -- '--begin keyboard packet--' |
  grep -E 'keyAction|keyCode|modifiers' | paste - - - >"$out/host-keys.txt" || true
# A key-down (keyAction 3) of key code $1 with modifiers $2 (04 Alt, 08 Super) reached the Host.
got() {
  grep -q "keyAction \[00000003\].*keyCode \[$1\].*modifiers \[$2\]" "$out/host-keys.txt" && hit=1 || hit=0
  check "$hit" "the Host got $3"
}
got 8041 00 "A"
# Super alone, then with T, Tab and Esc: four presses, so a lost one cannot hide behind the others.
supers="$(grep -c 'keyAction \[00000003\].*keyCode \[805B\]' "$out/host-keys.txt" || true)"
[ "$supers" = 4 ] && hit=1 || hit=0
check "$hit" "the Host got Super each of the 4 times (got $supers)"
got 8054 08 "T with Super held"
got 8009 04 "Tab with Alt held"
got 8009 08 "Tab with Super held"
got 801B 08 "Esc with Super held"

say "the same Stream with Input grab off"
feed vkbd key:ctrl+alt+shift+z || true
sleep 1
press_all off
all_fired off "with Input grab off"
kill -0 "$lumen_pid" 2>/dev/null && alive=1 || alive=0
check "$alive" "lumen ran the whole Stream (log: $out/stream.log)"

[ "$ok" = 1 ] || fail "some steps failed; logs in $out"
say "hyprland-check: OK"
