#!/usr/bin/env bash
# Paste as typing from lumen's own window, by its Key combo, into a Linux Host with a real uinput keyboard,
# all on this machine (T118). The window path of scripts/nested-host/check.sh (T117), which pastes from an
# example instead.
#
# The Host side is check.sh's: a headless sway of its own (never the person's live session) with
# grab-only.so, and a second Sunshine of its own on base port NESTED_HOST_PORT (default 61989) that captures
# that sway, with `cat > out.txt` in a foot terminal there.
#
# The Client side is a second headless sway in a runtime folder of its own, with no input devices but the
# virtual keyboard of scripts/desktop-check/vkbd.py (a Wayland protocol, not uinput). In it:
#   1. lumen (target/release/lumen) pairs a fresh Client identity and opens a first Stream that sends no
#      input (`lumen live-check`), so that Sunshine makes its uinput devices and the Host sway grabs them;
#   2. the text is put in that sway's clipboard (wl-copy);
#   3. `lumen connect` opens lumen's window with a Stream from the nested Host;
#   4. the virtual keyboard presses Paste as typing's Key combo, Ctrl+Alt+Shift+V, in lumen's window.
# out.txt on the Host is then compared with the text copied. Exit status 0 when they match.
#
# Usage: scripts/nested-host/window-check.sh [work-dir]   (default: a new folder under ${TMPDIR:-/tmp})
# Needs: what check.sh needs, and grim, wl-copy, uv; built:
#   cargo build --release --locked -p lumen-app --bin lumen
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
port="${NESTED_HOST_PORT:-61989}"
work="${1:-$(mktemp -d "${TMPDIR:-/tmp}/lumen-nested-window.XXXXXX")}"
mkdir -p "$work/home/.config/sunshine" "$work/client"
lumen="${NESTED_HOST_LUMEN:-$repo/target/release/lumen}"
[ -x "$lumen" ] || { echo "build it first: cargo build --release --locked -p lumen-app --bin lumen" >&2; exit 2; }
for tool in sway foot sunshine cc curl jq grim wl-copy uv; do
  command -v "$tool" >/dev/null || { echo "$tool is not installed" >&2; exit 2; }
done

for p in $((port - 5)) "$port" $((port + 1)) $((port + 21)); do
  if ss -ltn "sport = :$p" | grep -q LISTEN; then echo "port $p is in use" >&2; exit 2; fi
done

host_sway_pid="" sunshine_pid="" pair_pid="" sway_pid="" device_pid="" lumen_pid="" client_run=""
cleanup() {
  local pid status=$?
  # A killed program's wait returns non-zero, which set -e would take for a failure and end the trap early.
  set +e
  for pid in "$lumen_pid" "$pair_pid" "$device_pid" "$sway_pid" "$sunshine_pid" "$host_sway_pid"; do
    [ -n "$pid" ] || continue
    kill "$pid" 2>/dev/null
    wait "$pid" 2>/dev/null
  done
  [ -z "$client_run" ] || rm -rf -- "$client_run"
  exit "$status"
}
trap cleanup EXIT
# The Client sway's runtime folder: short, as a socket path must fit in 108 bytes. Deleted at the end.
client_run="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/lnw.XXXXXX")"

# ---- The Host: check.sh's headless sway with grab-only.so, and a second Sunshine ----

cc -shared -fPIC -O2 -o "$work/grab-only.so" "$here/grab-only.c" -ldl
# sway has a file capability (cap_sys_nice), for which the loader ignores LD_PRELOAD; a copy has none.
cp "$(command -v sway)" "$work/sway"

# The text to paste: capitals, ASCII symbols, a tab, trailing spaces and several lines. Its last newline is
# copied too, and Paste as typing types it as Enter, so cat writes the last line.
printf '%s\n' \
  'Hello, World! The QUICK brown Fox #42' \
  '~`!@#$%^&*()-_=+[]{}\|;:'"'"'",.<>/?' \
  $'\tA tab first, two spaces last  ' \
  'echo "$HOME" && ls -la | grep -v x > /dev/null' \
  'Last line: MiXeD 0123456789.' >"$work/copied.txt"

# Every event node already there is refused to the Host sway; only the new Sunshine's devices are let in.
skip="$(printf '%s:' /dev/input/event*)"

typed="$work/out.txt"
cat >"$work/sway.conf" <<CONF
output HEADLESS-1 resolution 1280x720
input * xkb_layout us
xwayland disable
exec sh -c 'echo "\$WAYLAND_DISPLAY" > "$work/display"'
exec env -u LD_PRELOAD foot -e sh -c 'exec cat > "$typed"'
CONF

env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK \
  WLR_BACKENDS=headless,libinput WLR_HEADLESS_OUTPUTS=1 LIBSEAT_BACKEND=noop WLR_LIBINPUT_NO_DEVICES=1 \
  NESTED_HOST_GRAB_SKIP="$skip" LD_PRELOAD="$work/grab-only.so" \
  "$work/sway" -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
host_sway_pid=$!

display=""
for _ in $(seq 100); do
  display="$(cat "$work/display" 2>/dev/null || true)"
  [ -n "$display" ] && break
  kill -0 "$host_sway_pid" || { cat "$work/sway.log" >&2; exit 1; }
  sleep 0.1
done
[ -n "$display" ] || { echo "the Host sway gave no display" >&2; exit 1; }
echo "Host sway on $display"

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

# ---- The Client: a second headless sway, lumen and a virtual keyboard ----

# session.sh's sway, virtual device and feed, with this run's folders. From here on every Client program
# talks to the Client sway only (its own runtime folder).
here_scripts="$repo/scripts"
out="$work/client" run="$client_run"
# shellcheck source=scripts/desktop-check/session.sh
here="$here_scripts" . "$repo/scripts/desktop-check/session.sh"
here="$here_scripts"
nested_env

printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\nresolution = "1280x720"\nfps = 30\n' \
  >"$cfg/lumen/lumen.toml"

# Pair, and a first Stream that sends no input (live-check sends none without --send-input): Sunshine makes
# its uinput devices at the first Stream, and they must be grabbed before any key is typed. The PIN is
# entered as a person would in the web UI.
pin="$(printf '%04d' $((RANDOM % 10000)))"
LUMEN_PAIR_PIN="$pin" "$lumen" live-check "127.0.0.1:$port" --config "$cfg/lumen" --seconds 3 --no-audio \
  >"$out/pair.log" 2>&1 &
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
  '{pin: env.NESTED_HOST_PIN, name: "lumen-window-check"} + (if $id == "" then {} else {pairing_id: $id} end)' |
  curl -sS -k -m 10 -u "$user:$pass" -H 'Content-Type: application/json' --data-binary @- "$api" >/dev/null
wait "$pair_pid" || { pair_pid=""; cat "$out/pair.log" >&2; exit 1; }
pair_pid=""
echo "paired, first Stream done"
sleep 2
grep "grab-only" "$work/sway.log" || true
# Without the grab the key presses would also reach the person's own desktop: then type nothing.
grep -q "grab-only: grabbed .*Keyboard" "$work/sway.log" ||
  { echo "the Host sway did not grab the new Sunshine's keyboard; nothing was typed" >&2; exit 1; }

start_sway
start_device vkbd -
# wl-copy stays behind to serve the text until the Client sway ends.
wl-copy --type 'text/plain;charset=utf-8' <"$work/copied.txt"

LUMEN_LOG=info "$lumen" connect "127.0.0.1:$port" >"$out/lumen.log" 2>&1 &
lumen_pid=$!
sleep 8
kill -0 "$lumen_pid" 2>/dev/null || { echo "lumen's window closed early" >&2; tail -30 "$out/lumen.log" >&2; exit 1; }
swaymsg -s "$(echo "$run"/sway-ipc.*.sock)" -t get_tree | jq -e '[.. | objects | select(.pid? != null)] | length > 0' >/dev/null ||
  { echo "lumen opened no window" >&2; exit 1; }
grim "$out/before.png"

echo "pressing Ctrl+Alt+Shift+V in lumen's window"
feed vkbd "key:ctrl+alt+shift+v" || { echo "the virtual keyboard did not press the Key combo" >&2; exit 1; }

want="$(wc -c <"$work/copied.txt")"
for _ in $(seq 60); do
  [ "$(wc -c <"$typed" 2>/dev/null || echo 0)" -ge "$want" ] && break
  sleep 0.5
done
sleep 1
grim "$out/after.png"
grep -i "paste as typing" "$out/lumen.log" || true
# What reached the Host and what the Host's own keyboard lost on the way to sway: Sunshine logs each key
# packet at debug level, and grab-only.so each SYN_DROPPED (the kernel's buffer for the device was full).
[ "${NESTED_HOST_LOG_LEVEL:-info}" = debug ] &&
  echo "key packets the nested Sunshine got: $(grep -c 'begin keyboard packet' "$work/sunshine.log")"
grep "SYN_DROPPED" "$work/sway.log" || echo "no SYN_DROPPED on the Host's devices"

if cmp "$work/copied.txt" "$typed"; then
  echo "PASS: the text typed on the nested Host from lumen's window is identical to the text copied ($(wc -c <"$typed") bytes)"
else
  echo "FAIL: the text typed differs from the text copied" >&2
  diff <(od -c "$work/copied.txt") <(od -c "$typed") >&2 || true
  exit 1
fi
