#!/usr/bin/env bash
# Key-repeat check (never run by the test gate): real compositor key repeat through winit and lumen-input's Key
# combo engine, as lumen-app's stream window takes keys (`stream_key`: winit key -> lumen-input Key -> ComboEngine).
#
#   scripts/key-repeat-check.sh [wayland|x11|both]     (both by default)
#
# For each mode it starts a headless sway of its own (its own XDG_RUNTIME_DIR, no input devices, no uinput, so the
# person's desktop never sees a key), opens the probe window (scripts/key-repeat-probe) in it, and types with a
# Wayland virtual keyboard that uploads the standard US keymap (from xkbcli):
#   1. hold A for 1.5 s;
#   2. hold Left Ctrl, Left Alt, Left Shift, then X for 1.5 s, and release them all.
# Key repeat comes from sway's settings (300 ms delay, 20 per second): winit's own repeat on Wayland, and
# Xwayland's server-side repeat for x11 (the probe started with WAYLAND_DISPLAY unset, so winit uses X11).
# Passes when A repeats to the Host and is released, Ctrl+Alt+Shift+X runs ToggleFullscreen once while X repeats,
# X never reaches the Host, and the Host is left holding no key. Exits 0 when every mode passes.
# Needs: sway, swaymsg, xkbcli, and Xwayland for x11. Logs go to target/key-repeat-check/.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)

modes=(wayland x11)
case "${1:-both}" in
  both) ;;
  wayland | x11) modes=("$1") ;;
  *)
    echo "usage: $0 [wayland|x11|both]" >&2
    exit 2
    ;;
esac

need=(sway swaymsg xkbcli)
for m in "${modes[@]}"; do [ "$m" = x11 ] && need+=(Xwayland); done
for tool in "${need[@]}"; do
  if ! command -v "$tool" >/dev/null; then
    echo "key-repeat-check: $tool is not installed" >&2
    exit 2
  fi
done

export CARGO_TARGET_DIR="$root/target"
cargo build --locked --quiet --manifest-path scripts/key-repeat-probe/Cargo.toml --bins
probe="$root/target/debug/key-repeat-probe"
vkbd="$root/target/debug/vkbd"

logs="$root/target/key-repeat-check"
mkdir -p "$logs"
# The standard US keymap, so the virtual keyboard's evdev codes reach the window unchanged.
xkbcli compile-keymap --layout us >"$logs/us.xkb"

# Wait up to $2 tenths of a second for the extended regex $3 to match a line of file $1.
wait_for_line() {
  local i
  for ((i = 0; i < $2; i++)); do
    if [ -f "$1" ] && grep -Eq "$3" "$1"; then return 0; fi
    sleep 0.1
  done
  return 1
}

rt=""
sway_pid=""
probe_pid=""
cleanup() {
  if [ -n "$probe_pid" ]; then kill "$probe_pid" 2>/dev/null || true; wait "$probe_pid" 2>/dev/null || true; fi
  if [ -n "$sway_pid" ]; then kill "$sway_pid" 2>/dev/null || true; wait "$sway_pid" 2>/dev/null || true; fi
  if [ -n "$rt" ] && [ -d "$rt" ]; then rm -r -- "$rt"; fi
  rt="" sway_pid="" probe_pid=""
}
trap cleanup EXIT

# Run one mode; print its log and return 0 when it passed.
run_mode() {
  local mode=$1 out="$logs/probe-$1.txt" swaylog="$logs/sway-$1.log"
  rm -f -- "$out"
  # A short private runtime dir: Wayland socket paths must stay under 108 bytes.
  rt=$(mktemp -d "${TMPDIR:-/tmp}/lumen-keyrep.XXXXXX")
  chmod 700 "$rt"
  local xwayland=disable
  [ "$mode" = x11 ] && xwayland=enable
  cat >"$rt/sway.conf" <<EOF
xwayland $xwayland
output HEADLESS-1 resolution 1280x720
input type:keyboard {
    repeat_delay 300
    repeat_rate 20
}
default_border none
EOF
  (
    unset WAYLAND_DISPLAY DISPLAY SWAYSOCK I3SOCK
    export XDG_RUNTIME_DIR="$rt" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman
    exec sway -c "$rt/sway.conf"
  ) >"$swaylog" 2>&1 &
  sway_pid=$!

  local display="" sock="" i
  for ((i = 0; i < 100; i++)); do
    display=$(find "$rt" -maxdepth 1 -name 'wayland-[0-9]*' ! -name '*.lock' -printf '%f\n' | head -1)
    sock=$(find "$rt" -maxdepth 1 -name 'sway-ipc.*.sock' | head -1)
    [ -n "$display" ] && [ -n "$sock" ] && break
    if ! kill -0 "$sway_pid" 2>/dev/null; then break; fi
    sleep 0.1
  done
  if [ -z "$display" ] || [ -z "$sock" ]; then
    echo "[$mode] FAIL: headless sway did not start (log: $swaylog)"
    cat "$swaylog"
    cleanup
    return 1
  fi

  if [ "$mode" = x11 ]; then
    # Started by sway, so it gets sway's Xwayland DISPLAY; without WAYLAND_DISPLAY winit picks X11.
    # A wrapper file, as sway would split an exec command line at its `;`.
    cat >"$rt/run-probe.sh" <<EOF
#!/bin/sh
unset WAYLAND_DISPLAY
code=0
$(printf %q "$probe") 30 > $(printf %q "$out") 2>&1 || code=\$?
echo "EXIT \$code" >> $(printf %q "$out")
EOF
    chmod +x "$rt/run-probe.sh"
    XDG_RUNTIME_DIR="$rt" swaymsg -s "$sock" exec "$rt/run-probe.sh" >/dev/null
  else
    (
      code=0
      XDG_RUNTIME_DIR="$rt" WAYLAND_DISPLAY="$display" "$probe" 30 || code=$?
      echo "EXIT $code"
    ) >"$out" 2>&1 &
    probe_pid=$!
  fi

  local ok=0
  # The seat has no keyboard until the virtual keyboard exists, so on Wayland the window gets keyboard focus only
  # then: wait for the window, and let the virtual keyboard wait 0.8 s before its first key.
  if ! wait_for_line "$out" 200 '^READY'; then
    echo "[$mode] FAIL: the probe window did not open"
    ok=1
  else
    sleep 1
    # evdev codes: A=30, X=45, Left Ctrl=29, Left Alt=56, Left Shift=42.
    if ! XDG_RUNTIME_DIR="$rt" WAYLAND_DISPLAY="$display" "$vkbd" "$logs/us.xkb" \
      s:800 d:30 s:1500 u:30 s:600 \
      d:29 s:100 d:56 s:100 d:42 s:1200 d:45 s:1500 u:45 s:100 u:42 s:50 u:56 s:50 u:29 s:300; then
      echo "[$mode] FAIL: the virtual keyboard failed"
      ok=1
    elif ! wait_for_line "$out" 300 '^EXIT '; then
      echo "[$mode] FAIL: the probe did not end"
      ok=1
    elif ! grep -q '^RESULT PASS' "$out" || ! grep -q '^EXIT 0$' "$out"; then
      ok=1
    fi
  fi
  echo "----- [$mode] probe output ($out)"
  cat "$out" 2>/dev/null || true
  cleanup
  if [ $ok = 0 ]; then echo "[$mode] PASS"; else echo "[$mode] FAIL (sway log: $swaylog)"; fi
  return $ok
}

failed=()
for m in "${modes[@]}"; do
  run_mode "$m" || failed+=("$m")
done
if [ ${#failed[@]} -gt 0 ]; then
  echo "key-repeat-check: FAIL (${failed[*]})"
  exit 1
fi
echo "key-repeat-check: PASS (${modes[*]})"
