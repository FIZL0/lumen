#!/usr/bin/env python3
"""Does a recorded WAV hold a steady sine tone? The offline half of a sound check on the app's own output.

Usage: scripts/tone-check.py FILE.wav TONE_HZ

FILE.wav is 16-bit PCM, 48 kHz, one or two channels (scripts/app-user.sh records one with APP_USER_SOUND=1). It is
cut into 100 ms windows and each channel of each window is measured as audio_tone_live measures the Stream's
decoded audio (crates/lumen-proto/examples/audio_tone_live.rs): its level in dBFS and the share of its energy at
TONE_HZ (Goertzel). A window holds the tone when every channel is louder than -40 dBFS with 0.9 or more of it at
TONE_HZ. It passes (exit 0) when 10 windows in a row (1 s) hold the tone, and prints how many windows were silent,
held the tone or held other sound. Standard library only.
"""

import math
import struct
import sys
import wave

RATE = 48_000
WINDOW = RATE // 10  # 100 ms: a whole number of cycles for any tone in whole tens of Hz
TONE_WINDOWS = 10
MIN_TONE_DBFS = -40.0
MIN_TONE_SHARE = 0.9
SILENT_DBFS = -60.0


def channel_level(samples, tone_hz):
    """(dBFS, share of the energy at tone_hz) of one channel's window, samples in -1.0..1.0."""
    n = len(samples)
    energy = sum(s * s for s in samples)
    dbfs = 20.0 * math.log10(math.sqrt(energy / n)) if energy > 0 else -math.inf
    coeff = 2.0 * math.cos(2.0 * math.pi * tone_hz / RATE)
    s1 = s2 = 0.0
    for x in samples:
        s1, s2 = x + coeff * s1 - s2, s1
    power = s1 * s1 + s2 * s2 - coeff * s1 * s2
    share = min(power / (energy * n / 2.0), 1.0) if energy > 0 else 0.0
    return dbfs, share


def main(argv):
    if len(argv) != 3:
        print("usage: tone-check.py FILE.wav TONE_HZ", file=sys.stderr)
        return 2
    path, tone_hz = argv[1], float(argv[2])
    with wave.open(path, "rb") as w:
        channels, width, rate = w.getnchannels(), w.getsampwidth(), w.getframerate()
        if width != 2 or rate != RATE or channels not in (1, 2):
            print(f"tone-check: {path}: want 16-bit 48 kHz mono or stereo, got {8 * width}-bit "
                  f"{rate} Hz {channels} ch", file=sys.stderr)
            return 2
        data = w.readframes(w.getnframes())
    values = struct.unpack(f"<{len(data) // 2}h", data[: len(data) // 2 * 2])
    frames = len(values) // channels
    windows = silent = tone = other = run = best = 0
    first_tone = None
    weakest = None
    for start in range(0, frames - WINDOW + 1, WINDOW):
        levels = []
        for c in range(channels):
            chunk = values[(start * channels) + c:(start + WINDOW) * channels:channels]
            levels.append(channel_level([v / 32768.0 for v in chunk], tone_hz))
        windows += 1
        if all(db > MIN_TONE_DBFS and share >= MIN_TONE_SHARE for db, share in levels):
            tone += 1
            run += 1
            if first_tone is None:
                first_tone = start / RATE
            weakest = levels if weakest is None else [
                (min(a[0], b[0]), min(a[1], b[1])) for a, b in zip(weakest, levels)]
            best = max(best, run)
        else:
            run = 0
            if all(db < SILENT_DBFS for db, _ in levels):
                silent += 1
            else:
                other += 1
    print(f"tone-check: {windows} windows of 100 ms: {silent} silent, {tone} with the {tone_hz:g} Hz tone, "
          f"{other} with other sound; longest tone run {best} windows")
    if first_tone is not None:
        print(f"tone-check: first tone window at {first_tone:.1f} s; weakest: " + "; ".join(
            f"ch{c} {db:.1f} dBFS, {share:.3f} at the tone" for c, (db, share) in enumerate(weakest)))
    if best >= TONE_WINDOWS:
        print("tone-check: OK")
        return 0
    print(f"tone-check: FAILED: no {TONE_WINDOWS} windows in a row held the tone", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
