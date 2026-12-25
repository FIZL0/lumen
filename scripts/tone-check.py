#!/usr/bin/env python3
"""Does a recorded WAV hold a steady sine tone? The offline half of a sound check on the app's own output.

Usage: scripts/tone-check.py FILE.wav TONE_HZ

FILE.wav is 16-bit PCM, 48 kHz, one or two channels (scripts/app-user.sh records one with APP_USER_SOUND=1). It is
cut into 100 ms windows. For each channel of each window: its level in dBFS, its loudest frequency, and the share
of its energy near TONE_HZ (Hann window, energy within 1 % of TONE_HZ plus the window's 20 Hz main lobe). The band
is wider than audio_tone_live's exact Goertzel bin (crates/lumen-proto/examples/audio_tone_live.rs) because what the
app plays went through lumen's adaptive playback rate, which speeds the sound up or slows it down by up to 0.5 %
to keep its buffer filled. In T133's five Apollo Streams a 1000 Hz tone's loudest frequency read 993 to 1005 Hz:
the rate change, and the frequency of a short window measured a little off when the window holds a rate change or
the Host's loop restarting. The 1 % margin covers both.

A window holds the tone when every channel is louder than -40 dBFS, its loudest frequency is within 1 % of TONE_HZ
and 0.9 or more of its energy is in the band. It passes
(exit 0) when 10 windows in a row (1 s) hold the tone. It prints how many windows were silent, held the tone or held
other sound, and the loudest frequencies seen in tone windows. Needs numpy.
"""

import sys
import wave

try:
    import numpy as np
except ImportError:
    print("tone-check: needs numpy (pacman -S python-numpy, or: uv run --with numpy scripts/tone-check.py ...)",
          file=sys.stderr)
    sys.exit(2)

RATE = 48_000
WINDOW = RATE // 10  # 100 ms
PAD = 16  # zero padding, for a 0.6 Hz frequency grid
RATE_SPREAD = 0.01  # the band's half width, as a share of the tone (the playback rate moves up to 0.5 %)
MAIN_LOBE_HZ = 2 * RATE / WINDOW  # a Hann window's main lobe half width: 20 Hz for 100 ms
TONE_WINDOWS = 10
MIN_TONE_DBFS = -40.0
MIN_TONE_SHARE = 0.9
SILENT_DBFS = -60.0


def channel_level(samples, tone_hz):
    """(dBFS, loudest frequency, share of the energy in the band around tone_hz) of one channel's window."""
    mean_square = float(np.mean(samples * samples))
    if mean_square == 0.0:
        return -np.inf, 0.0, 0.0
    dbfs = 10.0 * np.log10(mean_square)
    spectrum = np.abs(np.fft.rfft(samples * np.hanning(len(samples)), n=len(samples) * PAD)) ** 2
    freqs = np.fft.rfftfreq(len(samples) * PAD, 1.0 / RATE)
    half = tone_hz * RATE_SPREAD + MAIN_LOBE_HZ
    band = (freqs >= tone_hz - half) & (freqs <= tone_hz + half)
    share = float(spectrum[band].sum() / spectrum.sum())
    return dbfs, float(freqs[np.argmax(spectrum)]), share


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
    values = np.frombuffer(data[: len(data) // (2 * channels) * 2 * channels], "<i2")
    values = values.reshape(-1, channels).astype(np.float64) / 32768.0
    windows = silent = tone = other = run = best = 0
    first_tone = None
    weakest = None
    peaks = []
    for start in range(0, len(values) - WINDOW + 1, WINDOW):
        levels = [channel_level(values[start:start + WINDOW, c], tone_hz) for c in range(channels)]
        windows += 1
        if all(db > MIN_TONE_DBFS and share >= MIN_TONE_SHARE and abs(peak - tone_hz) <= tone_hz * RATE_SPREAD
               for db, peak, share in levels):
            tone += 1
            run += 1
            best = max(best, run)
            if first_tone is None:
                first_tone = start / RATE
            weakest = [(db, share) for db, _, share in levels] if weakest is None else [
                (min(w[0], l[0]), min(w[1], l[2])) for w, l in zip(weakest, levels)]
            peaks.extend(peak for _, peak, _ in levels)
        else:
            run = 0
            if all(db < SILENT_DBFS for db, _, _ in levels):
                silent += 1
            else:
                other += 1
    print(f"tone-check: {windows} windows of 100 ms: {silent} silent, {tone} with the {tone_hz:g} Hz tone, "
          f"{other} with other sound; longest tone run {best} windows")
    if first_tone is not None:
        print(f"tone-check: first tone window at {first_tone:.1f} s; loudest frequency {min(peaks):.1f} to "
              f"{max(peaks):.1f} Hz; weakest: " + "; ".join(
                  f"ch{c} {db:.1f} dBFS, {share:.3f} in the band" for c, (db, share) in enumerate(weakest)))
    if best >= TONE_WINDOWS:
        print("tone-check: OK")
        return 0
    print(f"tone-check: FAILED: no {TONE_WINDOWS} windows in a row held the tone", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
