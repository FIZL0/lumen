#!/usr/bin/env bash
# Paste as typing on a Linux Host with a real uinput keyboard, all on this machine (T117).
#
# Starts a headless sway of its own (never the person's live session), a second Sunshine of its own
# on base port NESTED_HOST_PORT (default 61989, away from the person's Sunshine on 47989 and the Test
# host on 57989) that captures that sway, pairs lumen's live example with it, pastes a text with
# capitals, symbols and several lines into `cat > out.txt` in a foot terminal there through
# `clipboard::paste_as_typing`, and compares out.txt with the text copied. Exit status 0 when they match.
#
# Sunshine types through the kernel's uinput, and those devices are seen by every compositor on the
# machine. The nested sway is started with grab-only.so (LD_PRELOAD), which grabs the new Sunshine's
# devices for the nested sway alone and keeps it away from every other input device, so the person's
# desktop gets no key press and the nested sway reads none of the person's.
#
# The nested Sunshine has its own HOME (state, credentials, certificate in the work folder) and no
# PulseAudio or session D-Bus, so it cannot change the person's sound settings.
#
# Usage: scripts/nested-host/check.sh [work-dir]   (default: a new folder under ${TMPDIR:-/tmp})
# Needs: sway, foot, sunshine, cc, curl, jq, and read access to /dev/input (the input group); built
#   cargo build -p lumen-app --example soft_keyboard_live
#   cargo build -p lumen-proto --example stream_live
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
port="${NESTED_HOST_PORT:-61989}"
work="${1:-$(mktemp -d "${TMPDIR:-/tmp}/lumen-nested-host.XXXXXX")}"
mkdir -p "$work/home/.config/sunshine" "$work/pairing"
example="${NESTED_HOST_EXAMPLE:-$repo/target/debug/examples/soft_keyboard_live}"
warmup="${NESTED_HOST_WARMUP:-$repo/target/debug/examples/stream_live}"
[ -x "$example" ] && [ -x "$warmup" ] || {
  echo "build them first: cargo build -p lumen-app --example soft_keyboard_live && cargo build -p lumen-proto --example stream_live" >&2
  exit 2
}

for p in $((port - 5)) "$port" $((port + 1)) $((port + 21)); do
  if ss -ltn "sport = :$p" | grep -q LISTEN; then echo "port $p is in use" >&2; exit 2; fi
done

sway_pid="" sunshine_pid="" pair_pid=""
cleanup() {
  [ -n "$pair_pid" ] && kill "$pair_pid" 2>/dev/null && wait "$pair_pid" 2>/dev/null
  [ -n "$sunshine_pid" ] && kill "$sunshine_pid" 2>/dev/null && wait "$sunshine_pid" 2>/dev/null
  [ -n "$sway_pid" ] && kill "$sway_pid" 2>/dev/null && wait "$sway_pid" 2>/dev/null
  true
}
trap cleanup EXIT

cc -shared -fPIC -O2 -o "$work/grab-only.so" "$here/grab-only.c" -ldl
# sway is installed with a file capability (cap_sys_nice), and the loader ignores LD_PRELOAD for such
# a program, so the shim would silently not load. A copy has no capability.
cp "$(command -v sway)" "$work/sway"

# The text to paste: capitals, ASCII symbols, a tab, trailing spaces and several lines.
printf '%s\n' \
  'Hello, World! The QUICK brown Fox #42' \
  '~`!@#$%^&*()-_=+[]{}\|;:'"'"'",.<>/?' \
  $'\tA tab first, two spaces last  ' \
  'echo "$HOME" && ls -la | grep -v x > /dev/null' \
  'Last line: MiXeD 0123456789.' >"$work/copied.txt"
# The example adds its own Enter after the text, so the copied text goes without its last newline.
text="$(cat "$work/copied.txt")"

# Every event node that is already there is refused to the nested sway: the person's keyboard, mouse
# and the devices of their own Sunshine. Only the new Sunshine's devices are let in.
skip="$(printf '%s:' /dev/input/event*)"

out="$work/out.txt"
cat >"$work/sway.conf" <<CONF
output HEADLESS-1 resolution 1280x720
input * xkb_layout us
xwayland disable
exec sh -c 'echo "\$WAYLAND_DISPLAY" > "$work/display"'
exec env -u LD_PRELOAD foot -e sh -c 'stty -echo; exec cat > "$out"'
CONF

env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK \
  WLR_BACKENDS=headless,libinput WLR_HEADLESS_OUTPUTS=1 LIBSEAT_BACKEND=noop WLR_LIBINPUT_NO_DEVICES=1 \
  NESTED_HOST_GRAB_SKIP="$skip" LD_PRELOAD="$work/grab-only.so" \
  "$work/sway" -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
sway_pid=$!

display=""
for _ in $(seq 100); do
  display="$(cat "$work/display" 2>/dev/null || true)"
  [ -n "$display" ] && break
  kill -0 "$sway_pid" || { cat "$work/sway.log" >&2; exit 1; }
  sleep 0.1
done
[ -n "$display" ] || { echo "the nested sway gave no display" >&2; exit 1; }
echo "nested sway on $display"

conf="$work/home/.config/sunshine/sunshine.conf"
cat >"$conf" <<CONF
sunshine_name = lumen-nested-host
port = $port
capture = wlr
encoder = software
origin_web_ui_allowed = pc
upnp = disabled
min_log_level = ${NESTED_HOST_LOG_LEVEL:-info}
CONF
echo '{"env": {}, "apps": [{"name": "Desktop", "image-path": "desktop.png"}]}' \
  >"$work/home/.config/sunshine/apps.json"
user="lumen"
pass="$(head -c 18 /dev/urandom | base64 | tr -d '/+=')"

sunshine_env=(env -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE HOME="$work/home"
  XDG_CONFIG_HOME="$work/home/.config" WAYLAND_DISPLAY="$display"
  PULSE_SERVER=unix:/nonexistent PIPEWIRE_REMOTE=/nonexistent
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent)
"${sunshine_env[@]}" sunshine "$conf" --creds "$user" "$pass" >"$work/creds.log" 2>&1
"${sunshine_env[@]}" sunshine "$conf" >"$work/sunshine.log" 2>&1 &
sunshine_pid=$!

for _ in $(seq 120); do
  curl -s -m 2 "http://127.0.0.1:$port/serverinfo" | grep -q lumen-nested-host && break
  kill -0 "$sunshine_pid" || { tail -30 "$work/sunshine.log" >&2; exit 1; }
  sleep 0.5
done
curl -s -m 2 "http://127.0.0.1:$port/serverinfo" | grep -q lumen-nested-host ||
  { echo "the nested Sunshine did not answer on $port" >&2; tail -30 "$work/sunshine.log" >&2; exit 1; }
echo "nested Sunshine answers on $port"

# Pair, and open a first Stream that sends no input: Sunshine makes its uinput devices at the first
# Stream, and they must be grabbed before any key is typed. stream_live sends no key or mouse packet.
# The example waits for the PIN, which is entered as a person would in the web UI.
pin="$(printf '%04d' $((RANDOM % 10000)))"
"$warmup" 127.0.0.1 "$port" "$work/pairing" "$pin" >"$work/pair.log" 2>&1 &
pair_pid=$!
api="https://127.0.0.1:$((port + 1))/api/pin"
id=""
for _ in $(seq 60); do
  id="$(curl -sS -k -m 5 -u "$user:$pass" "$api" 2>/dev/null | jq -r '.pairings[0].id // empty' 2>/dev/null || true)"
  [ -n "$id" ] && break
  sleep 0.5
done
# Through jq's environment and curl's stdin, so the process list shows neither command with the PIN.
NESTED_HOST_PIN="$pin" jq -nc --arg id "$id" \
  '{pin: env.NESTED_HOST_PIN, name: "lumen-live-check"} + (if $id == "" then {} else {pairing_id: $id} end)' |
  curl -sS -k -m 10 -u "$user:$pass" -H 'Content-Type: application/json' --data-binary @- "$api" >/dev/null
wait "$pair_pid" || { pair_pid=""; cat "$work/pair.log" >&2; exit 1; }
pair_pid=""
echo "paired, first Stream done"
sleep 2
grep "grab-only" "$work/sway.log" || true
# Without the grab the key presses would also reach the person's own desktop: then type nothing.
grep -q "grab-only: grabbed .*Keyboard" "$work/sway.log" ||
  { echo "the nested sway did not grab the new Sunshine's keyboard; nothing was typed" >&2; exit 1; }

LUMEN_LIVE_PASTE=1 "$example" 127.0.0.1 "$port" "$work/pairing" "$text" | tee "$work/paste.log"
sleep 1

if cmp "$work/copied.txt" "$out"; then
  echo "PASS: the text typed on the nested Host is identical to the text copied ($(wc -c <"$out") bytes)"
else
  echo "FAIL: the text typed differs from the text copied" >&2
  diff <(od -c "$work/copied.txt") <(od -c "$out") >&2 || true
  exit 1
fi
