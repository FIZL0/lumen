#!/usr/bin/env bash
# Live check (never run by the test gate): a 4:4:4 Stream keeps coloured text sharp and in the right colours
# in lumen's window, through the GPU presenter (lumen-render), not only in the decoded frame.
# See docs/test-host.md, "Checking a 4:4:4 picture in lumen's window". Needs no Host and no person.
#
#   scripts/test-host/yuv444-window-live.sh
#
# 1. Starts a headless sway (1920x1080, no borders) in a runtime folder of its own, so nothing opens on the
#    person's screen, and its own Test host (container lumen-test-host-444w, base port 58989), whose software
#    encoder offers H.264 High 4:4:4.
# 2. Opens a white xterm with small red, green, blue, magenta, cyan and yellow text on the Host's screen, and
#    saves the Host's own screen (xwd) as the truth.
# 3. Pairs two fresh Client identities, one with Chroma Auto (must ask for 4:4:4) and one with Chroma 4:2:0 as
#    the control, both with a fixed 1920x1080 Stream so the window (1920x1080, the whole sway output) shows it 1:1.
# 4. Opens lumen's window (`lumen connect`) for each, waits for the picture and takes a screenshot of sway's
#    output (grim): this is what the presenter drew.
# 5. Compares the text window in each screenshot with the truth (RMSE, ImageMagick).
#
# Passes when the Auto window asked for 4:4:4, the control asked for 4:2:0, and the 4:4:4 screenshot's error is
# below 0.6 of the 4:2:0 one's. Pictures and logs stay in target/live-check/yuv444-window/.
#
# Needs: sway, grim, ImageMagick (magick), docker, curl, jq.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$root/target/live-check/yuv444-window"
export TEST_HOST_NAME="${TEST_HOST_NAME:-lumen-test-host-444w}"
export TEST_HOST_PORT="${TEST_HOST_PORT:-58989}"
name="$TEST_HOST_NAME"
address="127.0.0.1:$TEST_HOST_PORT"

fail() { echo "yuv444-window-live: $*" >&2; exit 1; }
for tool in sway grim magick docker curl jq; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done

(cd "$root" && cargo build -q --release --locked -p lumen-app --bin lumen)
lumen="$root/target/release/lumen"
mkdir -p "$out"
rm -f "$out"/*.png "$out"/*.log

run="$(mktemp -d -t lumen-yuv444-window.XXXXXX)"
sway_pid=""
lumen_pid=""
host_up=""
cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  rm -rf -- "$run"
  [ -z "$host_up" ] || "$here/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# Everything below talks to the nested sway only: its own runtime folder, never the person's.
export XDG_RUNTIME_DIR="$run"
export WAYLAND_DISPLAY=wayland-1
unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE

cat >"$out/sway.conf" <<EOF
output HEADLESS-1 resolution 1920x1080
default_border none
EOF
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$out/sway.conf" >"$out/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
[ -S "$run/wayland-1" ] || fail "sway did not start (log: $out/sway.log)"

if docker container inspect "$name" >/dev/null 2>&1; then
  "$here/down.sh" >/dev/null
fi
"$here/up.sh" >/dev/null
host_up=1

# The coloured text: small, thin strokes on white, where 4:2:0 smears the colour into its neighbours.
docker exec -d -e DISPLAY=:99 "$name" xterm -T lumen-colours -geometry 72x14+560+420 -bg white -fg black \
  -fa 'DejaVu Sans Mono' -fs 10 -e sh -c '
for c in 31 32 34 35 36 33; do
  printf "\033[%sm" "$c"
  echo "The quick brown fox jumps over the lazy dog 0123456789 ilI|/\\"
  printf "\033[1m"
  echo "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG #@%%&*()[]{}<>"
  printf "\033[0m"
done
exec sleep infinity'
geometry=""
for _ in $(seq 1 50); do
  geometry="$(docker exec -e DISPLAY=:99 "$name" xwininfo -name lumen-colours 2>/dev/null || true)"
  [ -n "$geometry" ] && break
  sleep 0.2
done
[ -n "$geometry" ] || fail "the coloured text window did not open"
sleep 1
x="$(printf '%s\n' "$geometry" | awk '/Absolute upper-left X/ {print $NF}')"
y="$(printf '%s\n' "$geometry" | awk '/Absolute upper-left Y/ {print $NF}')"
w="$(printf '%s\n' "$geometry" | awk '/Width:/ {print $NF}')"
h="$(printf '%s\n' "$geometry" | awk '/Height:/ {print $NF}')"
crop="${w}x${h}+${x}+${y}"
echo "the coloured text window is at $crop"

docker exec -e DISPLAY=:99 "$name" xwd -root -silent >"$run/truth.xwd"
magick "$run/truth.xwd" "$out/truth.png"
magick "$out/truth.png" -crop "$crop" +repage "$out/truth-text.png"

# One window Stream with a fresh identity; $1 is the run's name, $2 the chroma setting.
window() {
  local which="$1" chroma="$2" cfg="$run/$1" pin client
  mkdir -p "$cfg/lumen"
  printf '[settings]\nchroma = "%s"\nresolution = "1920x1080"\nfps = 30\naudio = false\n' "$chroma" \
    >"$cfg/lumen/lumen.toml"
  # Pair (a short Stream without a window) so that `connect` finds a paired Host.
  pin="$(shuf -i 1000-9999 -n 1)"
  LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 2 --no-audio \
    >"$out/$which-pair.log" 2>&1 &
  client=$!
  "$here/pin.sh" "$pin" >/dev/null || fail "the Test host did not take the PIN ($which)"
  wait "$client" || fail "pairing failed ($which); see $out/$which-pair.log"
  # The window: sway tiles it over the whole 1920x1080 output. The first-Stream hint shows at the top centre,
  # away from the text window.
  XDG_CONFIG_HOME="$cfg" LUMEN_LOG=info "$lumen" connect "$address" >"$out/$which.log" 2>&1 &
  lumen_pid=$!
  sleep 8
  kill -0 "$lumen_pid" 2>/dev/null || fail "lumen's window closed early ($which); see $out/$which.log"
  grim "$out/$which.png"
  kill "$lumen_pid"
  wait "$lumen_pid" 2>/dev/null || true
  lumen_pid=""
  local size
  size="$(magick identify -format '%wx%h' "$out/$which.png")"
  [ "$size" = 1920x1080 ] || fail "the screenshot is $size, not 1920x1080 ($which)"
  magick "$out/$which.png" -crop "$crop" +repage "$out/$which-text.png"
}

# RMSE of a crop against the truth, normalised to 0..1. compare exits 1 when the pictures differ, as they do.
rmse() {
  { magick compare -metric RMSE "$out/truth-text.png" "$1" null: 2>&1 || true; } |
    sed -n 's/.*(\([0-9.e-]*\)).*/\1/p'
}

window auto auto
window control yuv420

status=0
grep -q 'chroma="\?4:4:4' "$out/auto.log" || { echo "yuv444-window-live: the Auto window did not ask for 4:4:4" >&2; status=1; }
grep -q 'chroma="\?4:2:0' "$out/control.log" || { echo "yuv444-window-live: the control window did not ask for 4:2:0" >&2; status=1; }
e444="$(rmse "$out/auto-text.png")"
e420="$(rmse "$out/control-text.png")"
echo "coloured text error in lumen's window against the Host's own screen (RMSE, 0..1): 4:4:4 $e444, 4:2:0 $e420"
if ! awk -v a="$e444" -v b="$e420" 'BEGIN { exit !(a != "" && b != "" && a < 0.6 * b) }'; then
  echo "yuv444-window-live: the 4:4:4 window is not clearly closer to the Host's screen than the 4:2:0 window" >&2
  status=1
fi
# A side-by-side to look at: the Host's screen, the 4:4:4 window, the 4:2:0 window, top to bottom.
magick "$out/truth-text.png" "$out/auto-text.png" "$out/control-text.png" -append "$out/compare.png"
if [ "$status" -eq 0 ]; then
  echo "yuv444-window-live: OK (pictures in $out)"
else
  echo "yuv444-window-live: FAILED (pictures in $out)" >&2
fi
exit "$status"
