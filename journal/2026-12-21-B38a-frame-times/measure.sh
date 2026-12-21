#!/usr/bin/env bash
# B38a's measurement: a Stream of SECONDS s at 60 fps from the Test host at this machine's tailnet address, shown
# in lumen's window in a headless sway, with a busy terminal on the Host so frames are not empty. Prints the
# median and 95th percentile of each stage from lumen's "frame times" debug lines.
#
# Usage: measure.sh LUMEN_BINARY LABEL [SECONDS]     (TEST_HOST_ENCODER=vaapi for the GPU encoder and HEVC)
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
here="$root/scripts"
lumen="$(readlink -f "$1")"
label="$2"
seconds="${3:-60}"
out="$root/target/frame-times/$label"
export TEST_HOST_NAME=lumen-test-host-b38a TEST_HOST_PORT="${TEST_HOST_PORT:-59989}" TEST_HOST_LOG_LEVEL=debug
TEST_HOST_BIND="$(tailscale ip -4 | head -n1)"
export TEST_HOST_BIND
. "$here/desktop-check/session.sh"
mkdir -p "$out"
run="$(mktemp -d -t lumen-frame-times.XXXXXX)"
sway_pid="" lumen_pid="" host_up=""
cleanup() {
  [ -z "$lumen_pid" ] || kill "$lumen_pid" 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  rm -rf -- "$run"
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
}
trap cleanup EXIT
nested_env
start_sway
start_host
address="$TEST_HOST_BIND:$TEST_HOST_PORT"
pair_fresh 'audio = false'
docker exec -d -e DISPLAY=:99 "$TEST_HOST_NAME" xterm -geometry 200x60+0+0 -fs 10 -e \
  sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
# In /tmp (memory) while it runs: a slow write to a disk stops the window and the decode thread.
LUMEN_LOG=debug "$lumen" connect "$address" >"$run/lumen.log" 2>&1 &
lumen_pid=$!
sleep 5
# The stats Key combo twice: the Full overlay (keys as in scripts/desktop-check.sh).
for _ in 1 2; do
  timeout 60 uv run -q --no-project --with pywayland python -I "$here/desktop-check/vkbd.py" \
    down:29 down:56 down:42 tap:31 up:42 up:56 up:29 wait:800
done
grim "$out/shot.png"
sleep "$((seconds - 5))"
kill "$lumen_pid"; wait "$lumen_pid" 2>/dev/null || true; lumen_pid=""
cp "$run/lumen.log" "$out/lumen.log"
docker logs "$TEST_HOST_NAME" 2>&1 | grep -o 'packetSize:[0-9]*' | tail -n1 || true
uptime
python3 -I - "$out/lumen.log" <<'PY'
import re, sys
rows = []
replaced = 0
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    replaced += "frame replaced" in line
    if "frame times" in line:
        rows.append({k: float(v) for k, v in re.findall(r"(\w+)=([0-9.e-]+)", line)})
rows = rows[60:]  # the first second: setup and the first IDR frame
print(len(rows), "frames shown,", replaced, "replaced")
for k in ("packets", "queue", "decode", "copy", "redraw", "upload", "present", "total"):
    v = sorted(r[k] for r in rows)
    print(f"{k:8} median {v[len(v)//2]:7.2f}  p95 {v[int(len(v)*.95)]:7.2f}  max {v[-1]:7.2f} ms")
PY
