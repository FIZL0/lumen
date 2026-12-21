#!/usr/bin/env bash
# Live check that lumen keeps the Client's screen awake while a Stream shows, and only then (F67), on Linux with no
# person at the keyboard. It runs in a headless sway of its own with an idle timeout of 3 s (swayidle), so nothing
# opens on the person's screen and their own idle lock is left alone. It is never part of the test gate.
#
# Usage: scripts/keep-awake-check.sh      (about a minute once lumen is built)
#
# What it does:
#   1. With no lumen, the idle action must run (the timeout works in this sway).
#   2. Wayland: a Stream untouched for 9 s. The idle action must not run. Then the End Stream Key combo: lumen
#      stays open on the Host list, and the idle action must run.
#   3. X11, on an Xvfb of its own: the same with the X server's screensaver, set to 3 s (scripts/desktop-check/x11idle.py).
#      A stand-in for a desktop's idle lock (scripts/desktop-check/screensaver-bus.py, on a session bus of its own)
#      must also get lumen's Inhibit during the Stream and its UnInhibit after it.
#
# Exit status 0 when every step passed, 1 otherwise. Screenshots and logs go to target/keep-awake-check/.
#
# Needs: sway, grim, ImageMagick (magick), xkbcli, uv (for pywayland, python-xlib and dbus-next), dbus-daemon, docker;
# and swayidle, Xvfb and Mesa's lavapipe: Arch's packages of those not installed are fetched into ~/.cache/lumen/.
# Limits: a headless sway, and a stand-in for the X11 desktops' idle locks: no real one runs here. Not Xwayland,
# which has no MIT-SCREEN-SAVER extension, so there only the session bus call keeps the screen awake.
#
# Settings (environment):
#   TEST_HOST_PORT   the Test host's base port (default 60989, apart from other checks' Test hosts)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/keep-awake-check"
export TEST_HOST_NAME=lumen-test-host-awake
export TEST_HOST_PORT="${TEST_HOST_PORT:-60989}"

# shellcheck source=scripts/desktop-check/session.sh
. "$here/desktop-check/session.sh"
need sway grim magick xkbcli uv dbus-daemon docker
# As in desktop-check.sh: Arch package $1 unpacked into a cache folder, named after the package file. Sets $pkg_dir.
fetch_package() {
  command -v pacman >/dev/null || fail "$1 is not installed (and this is no Arch system to fetch it from)"
  local url
  url="$(pacman -Sp "$1" | tail -n1)"
  pkg_dir="$(basename "$url" .pkg.tar.zst)"
  pkg_dir="${XDG_CACHE_HOME:-$HOME/.cache}/lumen/${pkg_dir//:/_}"
  [ -e "$pkg_dir/.PKGINFO" ] && return 0
  say "fetching $1 into $pkg_dir"
  mkdir -p "$pkg_dir"
  curl -fsSL -o "$pkg_dir/package.tar.zst" "$url" || fail "could not download $url"
  tar --zstd -xf "$pkg_dir/package.tar.zst" -C "$pkg_dir"
}
swayidle="$(command -v swayidle)" || { fetch_package swayidle; swayidle="$pkg_dir/usr/bin/swayidle"; }
xvfb="$(command -v Xvfb)" || { fetch_package xorg-server-xvfb; xvfb="$pkg_dir/usr/bin/Xvfb"; }
# Xvfb has no DRI3, so lumen draws there through Mesa's software Vulkan driver.
lvp_icd="$(find /usr/share/vulkan/icd.d -name 'lvp_icd*.json' 2>/dev/null | head -n1)"
lvp_lib=""
if [ -z "$lvp_icd" ]; then
  fetch_package vulkan-swrast
  lvp_icd="$pkg_dir/usr/share/vulkan/icd.d/lvp_icd.json"
  lvp_lib="$pkg_dir/usr/lib"
fi

mkdir -p "$out"
run="$(mktemp -d -t lumen-keep-awake.XXXXXX)"
pids=()
lumen_pid=""
idle_pid=""
host_up=""
cleanup() {
  local pid
  for pid in $lumen_pid $idle_pid "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  rm -rf -- "$run" || true
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT

nested_env

say "building lumen"
(cd "$root" && cargo build -q --release --locked -p lumen-app)
lumen="$root/target/release/lumen"

say "starting a headless sway and a session bus of its own"
# Never the person's session bus: lumen would hold their own idle lock off.
# And it starts no services of the desktop's by itself (gvfs would mount a folder in $run).
cat >"$run/bus.conf" <<CONF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$run/bus</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
CONF
dbus-daemon --config-file="$run/bus.conf" --nofork --nopidfile >"$out/dbus.log" 2>&1 &
pids+=($!)
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/bus"
for _ in $(seq 1 50); do [ -S "$run/bus" ] && break; sleep 0.1; done
start_sway "xwayland disable"
pids+=("$sway_pid")
uv run -q --no-project --with dbus-next python -I "$here/desktop-check/screensaver-bus.py" >"$out/bus.log" 2>&1 &
pids+=($!)
for _ in $(seq 1 100); do grep -q ready "$out/bus.log" && break; sleep 0.2; done
grep -q ready "$out/bus.log" || fail "the stand-in idle lock did not start (log: $out/bus.log)"

ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }
has() { grep -q "$1" "$2" && echo 1 || echo 0; }
# Each run has three steps of its own, named after it: idles (sets idle to 1 when the idle timeout of 3 s came
# within $1 seconds from now, else 0), shot (a screenshot, $1.png) and leave (the End Stream Key combo).
wayland_idles() {
  rm -f "$run/idle"
  "$swayidle" timeout 3 "touch $run/idle" >"$out/swayidle.log" 2>&1 &
  idle_pid=$!
  sleep "$1"
  kill -0 "$idle_pid" 2>/dev/null || fail "swayidle ended (log: $out/swayidle.log)"
  kill "$idle_pid"
  wait "$idle_pid" 2>/dev/null || true
  idle_pid=""
  [ -e "$run/idle" ] && idle=1 || idle=0
}
wayland_shot() { grim "$out/$1.png"; }
wayland_leave() {
  timeout 60 uv run -q --no-project --with pywayland python -I "$here/desktop-check/vkbd.py" key:ctrl+alt+shift+q
}
x11_py() {
  env -u WAYLAND_DISPLAY DISPLAY="$x11_display" timeout 60 uv run -q --no-project --with python-xlib \
    python -I "$here/desktop-check/$1.py" "${@:2}"
}
x11_idles() { idle="$(x11_py x11idle 3 "$1")"; }
x11_shot() { x11_py x11input shot:"$run/shot.ppm" >/dev/null && magick "$run/shot.ppm" "$out/$1.png"; }
# KEY_LEFTCTRL 29, KEY_LEFTALT 56, KEY_LEFTSHIFT 42, KEY_Q 16.
x11_leave() { x11_py x11input focus down:29 down:56 down:42 tap:16 up:42 up:56 up:29 >/dev/null; }

say "starting Xvfb"
"$xvfb" -displayfd 9 -screen 0 1920x1080x24 -nolisten tcp 9>"$run/xvfb-display" >"$out/xvfb.log" 2>&1 &
pids+=($!)
for _ in $(seq 1 50); do [ -s "$run/xvfb-display" ] && break; sleep 0.2; done
x11_display=":$(tr -d '\n' <"$run/xvfb-display")"
[ "$x11_display" != ":" ] || fail "Xvfb did not start (log: $out/xvfb.log)"

for name in wayland x11; do
  "${name}_idles" 5
  check "$idle" "$name: with no lumen, the idle timeout comes after 3 s"
done

say "starting the Test host on port $TEST_HOST_PORT and pairing"
start_host
pair_fresh 'audio = false'

# One untouched Stream, then the Host list. $1 names the run; the rest is lumen's environment.
awake_part() {
  local name="$1" log="$out/$1.log" spread
  shift
  say "$name Stream, untouched"
  env "$@" LUMEN_LOG=info "$lumen" connect "$address" >"$log" 2>&1 &
  lumen_pid=$!
  for _ in $(seq 1 50); do grep -q 'the Stream started' "$log" && break; sleep 0.2; done
  sleep 1.5
  "${name}_shot" "$name-stream"
  spread="$(magick "$out/$name-stream.png" -colorspace gray -format '%[fx:standard_deviation > 0.02 ? 1 : 0]' info:)"
  check "$spread" "$name: the Stream shows"
  "${name}_idles" 9
  check "$((1 - idle))" "$name: the idle timeout does not come in 9 s of a Stream"
  [ "$name" = wayland ] || check "$(has '^inhibit lumen' "$out/bus.log")" "$name: the desktop's idle lock was asked to wait"
  "${name}_leave"
  sleep 1.5
  "${name}_shot" "$name-left"
  "${name}_idles" 5
  kill -0 "$lumen_pid" 2>/dev/null && open=1 || open=0
  check "$open" "$name: lumen is still open after End Stream"
  check "$idle" "$name: the idle timeout comes once the Stream was left"
  [ "$name" = wayland ] || check "$(has '^uninhibit 67' "$out/bus.log")" "$name: the desktop's idle lock was let go"
  kill "$lumen_pid" 2>/dev/null || true
  wait "$lumen_pid" 2>/dev/null || true
  lumen_pid=""
}
awake_part wayland
awake_part x11 -u WAYLAND_DISPLAY DISPLAY="$x11_display" VK_DRIVER_FILES="$lvp_icd" \
  LD_LIBRARY_PATH="$lvp_lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

[ "$ok" = 1 ] || fail "some steps failed; screenshots and logs in $out"
say "keep-awake-check: OK"
