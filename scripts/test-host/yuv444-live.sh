#!/usr/bin/env bash
# Live check (never run by the test gate): a 4:4:4 Stream keeps coloured text sharp and in the right colours.
# See docs/test-host.md, "Checking a 4:4:4 Stream". Needs no Host and no person: it runs against its own Test host.
#
#   scripts/test-host/yuv444-live.sh
#
# 1. Starts its own Test host (container lumen-test-host-444, base port 60989), whose software encoder offers
#    H.264 High 4:4:4 (ServerCodecModeSupport bit 0x40000).
# 2. Opens a white xterm with small red, green, blue, magenta, cyan and yellow text on the Host's screen, and saves
#    the Host's own screen (xwd) as the truth.
# 3. Streams 1920x1080 (the Host's size, so nothing is scaled) twice with fresh lumen identities: with Chroma Auto,
#    which must ask for 4:4:4, and with Chroma 4:2:0 as the control. Each saves its last decoded frame.
# 4. Compares the text window in each frame with the truth (RMSE, ImageMagick).
#
# Passes when the Auto run asked for 4:4:4, the control asked for 4:2:0, and the 4:4:4 frame's error is below
# 0.6 of the 4:2:0 frame's. The frames, the truth and the crops stay in target/live-check/yuv444/ to look at.
set -euo pipefail
cd "$(dirname "$0")/../.."

export TEST_HOST_NAME="${TEST_HOST_NAME:-lumen-test-host-444}"
export TEST_HOST_PORT="${TEST_HOST_PORT:-60989}"
th=scripts/test-host
out=target/live-check/yuv444
port="$TEST_HOST_PORT"
name="$TEST_HOST_NAME"

cargo build --release --locked -p lumen-app --bin lumen
mkdir -p "$out"
rm -f "$out"/*.png "$out"/*.log

"$th/up.sh"
work="$(mktemp -d)"
cleanup() {
  rm -rf "$work"
  "$th/down.sh" || true
}
trap cleanup EXIT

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
[ -n "$geometry" ] || { echo "yuv444-live: the coloured text window did not open" >&2; exit 1; }
sleep 1
x="$(printf '%s\n' "$geometry" | awk '/Absolute upper-left X/ {print $NF}')"
y="$(printf '%s\n' "$geometry" | awk '/Absolute upper-left Y/ {print $NF}')"
w="$(printf '%s\n' "$geometry" | awk '/Width:/ {print $NF}')"
h="$(printf '%s\n' "$geometry" | awk '/Height:/ {print $NF}')"
crop="${w}x${h}+${x}+${y}"
echo "the coloured text window is at $crop"

docker exec -e DISPLAY=:99 "$name" xwd -root -silent >"$work/truth.xwd"
magick "$work/truth.xwd" "$out/truth.png"
magick "$out/truth.png" -crop "$crop" +repage "$out/truth-text.png"

# One Stream with a fresh identity; $1 is the run's name, $2 the chroma setting.
stream() {
  local run="$1" chroma="$2" config="$work/$1" pin pin_pid status=0
  mkdir -p "$config"
  printf '[settings]\nchroma = "%s"\n' "$chroma" >"$config/lumen.toml"
  pin="$(printf '%04d' $(( $(od -An -N2 -tu2 /dev/urandom) % 10000 )))"
  "$th/pin.sh" "$pin" lumen >/dev/null &
  pin_pid=$!
  LUMEN_LOG=info LUMEN_PAIR_PIN="$pin" target/release/lumen live-check "127.0.0.1:$port" --config "$config" \
    --seconds 6 --size 1920x1080 --fps 30 --no-audio --save-frame "$out/$run.png" \
    2>"$out/$run.log" || status=$?
  wait "$pin_pid" || { echo "yuv444-live: the Test host did not take the pairing PIN ($run)" >&2; return 1; }
  [ "$status" -eq 0 ] || { echo "yuv444-live: the $run Stream failed; see $out/$run.log" >&2; return 1; }
  magick "$out/$run.png" -crop "$crop" +repage "$out/$run-text.png"
}

# RMSE of a crop against the truth, normalised to 0..1. compare exits 1 when the pictures differ, as they do.
rmse() {
  local m
  m="$(magick compare -metric RMSE "$out/truth-text.png" "$1" null: 2>&1 || true)"
  printf '%s\n' "$m" | sed -n 's/.*(\(.*\)).*/\1/p'
}

stream auto auto
stream control yuv420

status=0
grep -q 'chroma="\?4:4:4' "$out/auto.log" || { echo "yuv444-live: the Auto Stream did not ask for 4:4:4" >&2; status=1; }
grep -q 'chroma="\?4:2:0' "$out/control.log" || { echo "yuv444-live: the control Stream did not ask for 4:2:0" >&2; status=1; }
e444="$(rmse "$out/auto-text.png")"
e420="$(rmse "$out/control-text.png")"
echo "coloured text error against the Host's own screen (RMSE, 0..1): 4:4:4 $e444, 4:2:0 $e420"
if ! awk -v a="$e444" -v b="$e420" 'BEGIN { exit !(a != "" && b != "" && a < 0.6 * b) }'; then
  echo "yuv444-live: the 4:4:4 frame is not clearly closer to the Host's screen than the 4:2:0 frame" >&2
  status=1
fi
if [ "$status" -eq 0 ]; then
  echo "yuv444-live: OK (pictures in $out)"
else
  echo "yuv444-live: FAILED (pictures in $out)" >&2
fi
exit "$status"
