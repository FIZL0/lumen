#!/usr/bin/env bash
# Audio check (a Live check, never run by the test gate): record what lumen plays and check it, so nobody has to
# listen. See docs/audio-check.md.
#
# Usage: scripts/audio-check.sh
#   TONE_HZ       the tone to play and look for (default 1000)
#   PLAY_HZ       the tone the Host plays (default TONE_HZ); another value is the negative control: the check fails
#   CALM_SECONDS  seconds recorded before and after the busy stretch (default 8)
#   BUSY_SECONDS  length of the CPU-busy stretch (default 6; 0 skips it)
#   BUSY_TARGET   audio (default): starve lumen's audio threads, as B7's reproducer did; all: starve all of lumen
#   MAX_GAP_MS    the longest gap allowed (default 50)
#   KEEP_RECORDING=1  keep the recording (target/audio-check/recording.f32, 48 kHz stereo float) and print its path
#
# It starts its own Test host (container lumen-test-host-audio, base port 61989, unless TEST_HOST_NAME or
# TEST_HOST_PORT say otherwise), makes a PipeWire null sink on this machine and points lumen's output at it, so
# nothing reaches the speakers. lumen pairs a fresh identity and streams; the Host plays a steady sine tone
# (PulseAudio's module-sine in Sunshine's Stream sink); the null sink's monitor is recorded with parec. Then a
# CPU-busy stretch starves lumen's audio threads on one CPU, as in B4/B7: their CPU weight drops to 1 and 20 busy
# loops share their CPU. Afterwards they get their CPU back. An FFT (Python with numpy) checks the recording before and after the
# stretch: the tone's pitch within 2 %, its level above -40 dBFS on both channels, and no gap over MAX_GAP_MS.
# Exit 0 on pass. The container, the null sink and the scopes are removed at the end, pass or fail.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
th="$here/test-host"
export TEST_HOST_NAME="${TEST_HOST_NAME:-lumen-test-host-audio}"
export TEST_HOST_PORT="${TEST_HOST_PORT:-61989}"
name="$TEST_HOST_NAME"
tone_hz="${TONE_HZ:-1000}"
play_hz="${PLAY_HZ:-$tone_hz}"
calm="${CALM_SECONDS:-8}"
busy="${BUSY_SECONDS:-6}"
max_gap_ms="${MAX_GAP_MS:-50}"
busy_target="${BUSY_TARGET:-audio}"
case "$busy_target" in
audio | all) ;;
*) echo "audio-check: BUSY_TARGET is audio or all" >&2 && exit 2 ;;
esac
# After the busy stretch lumen may reopen its output (B7's supervisor); this much time is given before checking.
recover=2
# Starving all of lumen makes the Host drop the Stream (B18); lumen notices 2 s after it runs again and starts the
# Stream again (F54), which takes a few seconds more before the sound is back.
if [ "$busy_target" = all ]; then
  recover=8
fi
# The Stream sink Sunshine creates on Linux and captures from.
host_sink="sink-sunshine-stereo"
tag="lumen-audio-check-$$"
sink="$tag"
rate=48000

say() { echo "audio-check: $*"; }
fail() {
  echo "audio-check: $*" >&2
  exit 1
}

for tool in docker pactl parec pacat python3 systemd-run systemctl taskset; do
  command -v "$tool" >/dev/null || fail "needs $tool"
done
python3 -c 'import numpy' 2>/dev/null || fail "needs Python's numpy (pacman -S python-numpy)"

(cd "$root" && cargo build -q --release --locked -p lumen-app --bin lumen)
lumen="$root/target/release/lumen"

out="$root/target/audio-check"
mkdir -p "$out"
work="$(mktemp -d)"
recording="$work/recording.f32"

"$th/up.sh"
module=""
rec_pid=""
lumen_pid=""
pin_pid=""
busy_pid=""
silence_pid=""
cleanup() {
  for p in "$busy_pid" "$lumen_pid" "$pin_pid" "$rec_pid" "$silence_pid"; do
    if [ -n "$p" ]; then
      kill "$p" 2>/dev/null || true
      wait "$p" 2>/dev/null || true
    fi
  done
  systemctl --user stop "$tag-busy.scope" "$tag-lumen.scope" 2>/dev/null || true
  if [ -n "$module" ]; then
    pactl unload-module "$module" || true
  fi
  if [ "${KEEP_RECORDING:-}" = 1 ] && [ -f "$recording" ]; then
    cp "$recording" "$out/recording.f32"
    say "recording kept in $out/recording.f32 ($rate Hz, 2 channels, float32)"
  fi
  rm -rf "$work"
  "$th/down.sh" || true
}
# Only now: a failed up.sh must not remove a container this run did not start.
trap cleanup EXIT

pactl_in_host() {
  docker exec -u "$(id -u):$(id -g)" -e XDG_RUNTIME_DIR=/state/home/.run "$name" pactl "$@"
}
# Wall-clock seconds, with nanoseconds; turned into seconds since the recording started before the analysis.
now() { date +%s.%N; }

# lumen's audio threads by name: its own (lumen-audio, lumen-audio-feeder, lumen-audio-output; the kernel keeps 15
# characters) and cpal's ALSA thread. PipeWire's real-time data-loop thread is left alone, as in B7's reproducer.
audio_threads() {
  local t comm
  for t in /proc/"$lumen_pid"/task/*; do
    comm="$(cat "$t/comm" 2>/dev/null)" || continue
    case "$comm" in
    lumen-audio* | cpal_alsa*) echo "${t##*/}" ;;
    esac
  done
}

# A backstop for PIPEWIRE_NODE: any stream lumen plays elsewhere is moved to the null sink, so the speakers stay
# quiet. Prints how many were moved.
keep_lumen_on_sink() {
  local sink_id moved=0 id
  sink_id="$(pactl -f json list short sinks | python3 -I -c '
import json, sys
print(next(s["index"] for s in json.load(sys.stdin) if s["name"] == sys.argv[1]))' "$sink")"
  for id in $(pactl -f json list sink-inputs | python3 -I -c '
import json, sys
for s in json.load(sys.stdin):
    if s["properties"].get("application.process.id") == sys.argv[1] and s["sink"] != int(sys.argv[2]):
        print(s["index"])' "$lumen_pid" "$sink_id"); do
    pactl move-sink-input "$id" "$sink"
    moved=$((moved + 1))
  done
  echo "$moved"
}

# lumen plays into this sink, not the speakers. PIPEWIRE_NODE is read by PipeWire's ALSA plugin, which cpal uses.
module="$(pactl load-module module-null-sink sink_name="$sink" rate="$rate" channels=2 format=float32le \
  sink_properties=device.description="$sink")"
# Silence played into the sink keeps it running when lumen's output closes, so the recording's clock stays the
# wall clock and a closed output shows as a gap.
pacat -d "$sink" --format=float32le --rate="$rate" --channels=2 --raw /dev/zero &
silence_pid=$!
parec -d "$sink.monitor" --format=float32le --rate="$rate" --channels=2 --raw >"$recording" &
rec_pid=$!
rec_start="$(now)"

# A fresh identity every run; the PIN is never printed (lumen reads it from the environment, pin.sh enters it).
pin="$(printf '%04d' $(($(od -An -N2 -tu2 /dev/urandom) % 10000)))"
"$th/pin.sh" "$pin" lumen >/dev/null &
pin_pid=$!

# The Stream lasts the whole timeline below, plus room for the start.
stream_seconds=$((calm + busy + recover + calm + 6))
# A scope of its own, so lumen's CPU weight can be lowered for the busy stretch and given back afterwards
# (lowering a process's own priority cannot be undone without privileges; a cgroup's weight can). Delegate=yes
# lets this script make the threaded child cgroup for the audio threads.
PIPEWIRE_NODE="$sink" LUMEN_PAIR_PIN="$pin" systemd-run --user --scope -q --unit="$tag-lumen" \
  -p Delegate=yes -p CPUWeight=100 \
  "$lumen" live-check "127.0.0.1:$TEST_HOST_PORT" --config "$work/config" --seconds "$stream_seconds" \
  --size 1280x720 --fps 30 2>"$work/lumen.log" >"$work/lumen.out" &
lumen_pid=$!

# Sunshine makes its sink when the Stream starts; play the tone into it then.
tone_start=""
for _ in $(seq 1 120); do
  kill -0 "$lumen_pid" 2>/dev/null || break
  if pactl_in_host list short sinks 2>/dev/null | grep -q "$host_sink"; then
    pactl_in_host load-module module-sine sink="$host_sink" frequency="$play_hz" >/dev/null
    tone_start="$(now)"
    say "the Host plays a $play_hz Hz tone"
    break
  fi
  sleep 0.5
done
if [ -z "$tone_start" ]; then
  cat "$work/lumen.log" >&2
  fail "Sunshine's sink $host_sink never appeared (did lumen pair and stream?)"
fi

sleep 1
moved="$(keep_lumen_on_sink)"
if [ "$moved" != 0 ]; then
  say "warning: lumen played to another sink, so $moved stream(s) were moved to $sink (PIPEWIRE_NODE not honoured?)"
fi
sleep "$((calm - 1))"
busy_start=""
busy_end=""
if [ "$busy" -gt 0 ]; then
  # Taken before lumen's threads are moved and pinned, so a short gap from that setup falls inside the busy
  # stretch, not at the end of the 'before' window (T135).
  busy_start="$(now)"
  cpu=$(($(nproc) - 1))
  all="0-$cpu"
  # Pins every thread of lumen to the CPUs $1. Not `taskset -a`: it stops at the first thread that ends while it
  # walks them ("failed to get pid N's affinity: No such process"). A thread that ends meanwhile is skipped; one
  # made meanwhile takes its creator's CPUs. Only lumen itself ending fails.
  pin_lumen() {
    local task
    for task in /proc/"$lumen_pid"/task/*; do
      taskset -cp "$1" "${task##*/}" >/dev/null 2>&1 || true
    done
    kill -0 "$lumen_pid" 2>/dev/null || fail "lumen ended before its threads could be put on CPUs $1"
    taskset -cp "$1" "$lumen_pid" >/dev/null || fail "could not put lumen on CPUs $1"
  }
  if [ "$busy_target" = all ]; then
    say "CPU-busy stretch: ${busy} s, all of lumen on CPU $cpu with CPU weight 1 beside 20 busy loops"
    systemctl --user set-property --runtime "$tag-lumen.scope" CPUWeight=1
    pin_lumen "$cpu"
  else
    # lumen's scope becomes a threaded cgroup root, and the audio threads move into a threaded child, so their
    # CPU weight can drop while the rest of lumen (network, video) runs on.
    cg="/sys/fs/cgroup$(cut -d: -f3- "/proc/$lumen_pid/cgroup" | tail -1)"
    mkdir "$cg/audio"
    echo threaded >"$cg/audio/cgroup.type"
    echo +cpu >"$cg/cgroup.subtree_control"
    tids="$(audio_threads)"
    [ -n "$tids" ] || fail "found none of lumen's audio threads (lumen-audio*, cpal_alsa*)"
    for t in $tids; do
      echo "$t" >"$cg/audio/cgroup.threads"
      taskset -cp "$cpu" "$t" >/dev/null
    done
    echo 1 >"$cg/audio/cpu.weight"
    say "CPU-busy stretch: ${busy} s, lumen's audio threads ($(echo $tids | wc -w)) on CPU $cpu with CPU weight 1 beside 20 busy loops"
  fi
  # The loops are stopped with their scope, which ends every process in it.
  systemd-run --user --scope -q --unit="$tag-busy" -p CPUWeight=10000 \
    taskset -c "$cpu" sh -c 'for i in $(seq 1 20); do (while :; do :; done) & done; wait' &
  busy_pid=$!
  sleep "$busy"
  systemctl --user stop "$tag-busy.scope"
  wait "$busy_pid" 2>/dev/null || true
  busy_pid=""
  busy_end="$(now)"
  if [ "$busy_target" = all ]; then
    pin_lumen "$all"
    systemctl --user set-property --runtime "$tag-lumen.scope" CPUWeight=100
    say "lumen has CPU weight $(systemctl --user show -P CPUWeight "$tag-lumen.scope") and CPUs $(taskset -cp "$lumen_pid" | sed 's/.*: //') again"
  else
    echo 100 >"$cg/audio/cpu.weight"
    # Threads made during the stretch (a reopened output) took the pinning too: free every audio thread now.
    for t in $(audio_threads); do
      taskset -cp "$all" "$t" >/dev/null 2>&1 || true
    done
    say "lumen's audio threads have CPU weight $(cat "$cg/audio/cpu.weight") and all CPUs again"
  fi
  sleep "$((recover + calm))"
fi
check_end="$(now)"

status=0
wait "$lumen_pid" || status=$?
lumen_pid=""
if [ "$status" -ne 0 ]; then
  cat "$work/lumen.log" >&2
  say "lumen live-check exited with $status"
fi
wait "$pin_pid" || true
pin_pid=""
kill "$rec_pid" 2>/dev/null || true
wait "$rec_pid" 2>/dev/null || true
rec_pid=""
kill "$silence_pid" 2>/dev/null || true
wait "$silence_pid" 2>/dev/null || true
silence_pid=""
# Each second's video line, then lumen's summary: a Stream that died in the busy stretch shows there.
cat "$work/lumen.out"
warnings="$(grep -c 'WARN.*lumen_audio::' "$work/lumen.log" || true)"
say "lumen logged $warnings lumen_audio warnings"

since() { python3 -c "import sys; print(float(sys.argv[1]) - float(sys.argv[2]))" "$1" "$rec_start"; }
args=("$recording" "$rate" "$tone_hz" "$max_gap_ms" "$(since "$tone_start")")
if [ -n "$busy_start" ]; then
  args+=("$(since "$busy_start")" "$(since "$busy_end")" "$recover")
else
  args+=(- - 0)
fi
args+=("$(since "$check_end")")

python3 -I - "${args[@]}" <<'PY' || status=1
import sys
import numpy as np

path, rate, tone, max_gap_ms, tone_at, busy_at, busy_end, recover, end_at = sys.argv[1:]
rate, tone, max_gap_ms = int(rate), float(tone), float(max_gap_ms)
tone_at, recover, end_at = float(tone_at), float(recover), float(end_at)
busy = busy_at != "-"

pcm = np.fromfile(path, dtype="<f4")
pcm = pcm[: len(pcm) // 2 * 2].reshape(-1, 2)
print(f"audio-check: recorded {len(pcm) / rate:.1f} s")
if len(pcm) / rate < end_at:
    # A recording that stops early would hide a gap at its end: fail rather than judge less than was planned.
    print(f"audio-check: FAILED: the recording ends at {len(pcm) / rate:.1f} s, before the check's end at {end_at:.1f} s")
    sys.exit(1)

WIN = rate // 100  # 10 ms
n_win = len(pcm) // WIN
frames = pcm[: n_win * WIN].reshape(n_win, WIN, 2)
# Level of each 10 ms window, per channel, in dBFS (a full-scale sine is -3 dBFS).
rms = np.sqrt(np.mean(frames.astype(np.float64) ** 2, axis=1))
db = 20 * np.log10(np.maximum(rms, 1e-9))
quiet_db = db.min(axis=1)  # the quieter channel decides

# The tone starts reaching lumen a little after the Host starts it: begin with the first loud window, then let the
# jitter buffer settle for 1 s.
start_win = int(tone_at * 100)
loud = np.nonzero(quiet_db[start_win:] > -40)[0]
if len(loud) == 0:
    print("audio-check: FAILED: no sound at all after the Host started the tone")
    sys.exit(1)
first = (start_win + loud[0]) / 100 + 1.0

segments = []
if busy:
    busy_at, busy_end = float(busy_at), float(busy_end)
    segments.append(("before the busy stretch", first, busy_at))
    segments.append(("after the busy stretch", busy_end + recover, end_at))
else:
    segments.append(("steady", first, end_at))


def gaps(lo, hi, floor):
    """Runs of 10 ms windows quieter than floor, as (start s, length ms)."""
    out, run = [], None
    for w in range(int(lo * 100), min(int(hi * 100), n_win)):
        if quiet_db[w] < floor:
            run = w if run is None else run
        elif run is not None:
            out.append((run / 100, (w - run) * 10))
            run = None
    if run is not None:
        out.append((run / 100, (int(hi * 100) - run) * 10))
    return out


ok = True
for label, lo, hi in segments:
    if hi - lo < 1.0:
        print(f"audio-check: FAILED: {label}: under 1 s to check ({lo:.1f}-{hi:.1f} s)")
        ok = False
        continue
    seg = pcm[int(lo * rate) : int(hi * rate)].astype(np.float64)
    mono = seg.mean(axis=1)
    spec = np.abs(np.fft.rfft(mono * np.hanning(len(mono)))) ** 2
    freqs = np.fft.rfftfreq(len(mono), 1 / rate)
    if spec.sum() == 0:  # digital silence
        spec[0] = 1e-30
    k = int(np.argmax(spec[1:])) + 1
    # Parabolic interpolation of the peak, in bins.
    if 1 <= k < len(spec) - 1 and spec[k] > 0:
        a, b, c = np.log(spec[k - 1 : k + 2] + 1e-30)
        k_f = k + 0.5 * (a - c) / (a - 2 * b + c)
    else:
        k_f = k
    pitch = k_f * rate / len(mono)
    band = np.abs(freqs - tone) <= tone * 0.02
    share = spec[band].sum() / spec.sum()
    level = 20 * np.log10(np.sqrt(np.mean(seg**2, axis=0)) + 1e-12)
    w_lo, w_hi = int(lo * 100), int(hi * 100)
    median = float(np.median(quiet_db[w_lo:w_hi]))
    floor = max(median - 20, -60)
    found = gaps(lo, hi, floor)
    longest = max((g[1] for g in found), default=0)
    print(
        f"audio-check: {label} ({lo:.1f}-{hi:.1f} s): pitch {pitch:.1f} Hz, "
        f"level L {level[0]:.1f} / R {level[1]:.1f} dBFS, {share:.3f} of the energy at the tone, "
        f"{len(found)} gaps (quieter than {floor:.0f} dBFS), longest {longest} ms"
    )
    if abs(pitch - tone) > tone * 0.02:
        print(f"audio-check: FAILED: {label}: the loudest pitch is {pitch:.1f} Hz, not {tone:.0f} Hz")
        ok = False
    if share < 0.9:
        print(f"audio-check: FAILED: {label}: only {share:.3f} of the energy is at {tone:.0f} Hz (0.9 needed)")
        ok = False
    if level.min() < -40:
        print(f"audio-check: FAILED: {label}: a channel is quieter than -40 dBFS")
        ok = False
    long = [g for g in found if g[1] > max_gap_ms]
    if long:
        listed = ", ".join(f"{ms} ms at {t:.2f} s" for t, ms in long[:10])
        print(f"audio-check: FAILED: {label}: {len(long)} gaps over {max_gap_ms:.0f} ms: {listed}")
        ok = False

if busy:
    # Reported, not judged: a starved output is expected to drop out during the stretch itself.
    w_lo, w_hi = int(busy_at * 100), int((busy_end + recover) * 100)
    silent = int(np.sum(quiet_db[w_lo:w_hi] < -60)) * 10
    print(f"audio-check: during the busy stretch and {recover:.0f} s after: {silent} ms quieter than -60 dBFS")

sys.exit(0 if ok else 1)
PY

if [ "$status" -eq 0 ]; then
  say "OK: the $tone_hz Hz tone was found, with no gap over $max_gap_ms ms"
else
  say "FAILED" >&2
fi
exit "$status"
