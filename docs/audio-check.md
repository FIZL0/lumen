# Audio check (`scripts/audio-check.sh`)

The audio check records what lumen plays and checks it with an FFT, so nobody has to listen. It is a Live check
against the Test host, run by a person or an agent by hand. It is not part of the test gate. It plays nothing
through the speakers.

```
scripts/audio-check.sh
```

## What it does

1. Builds lumen (release).
2. Starts its own Test host: container `lumen-test-host-audio`, base port 61989. It does not touch a Test host
   another check uses. `TEST_HOST_NAME` and `TEST_HOST_PORT` override these.
3. Makes a PipeWire null sink on this machine, `lumen-audio-check-<pid>`, and records its monitor with `parec`
   (48 kHz, stereo, float).
4. Runs `lumen live-check` with a fresh identity in a temporary folder. `PIPEWIRE_NODE` points lumen's output
   (cpal, through PipeWire's ALSA plugin) at the null sink. If lumen's stream still lands on another sink, the
   script moves it to the null sink and prints a warning. The script picks the PIN and enters it with
   `scripts/test-host/pin.sh`. The PIN is never printed.
5. Once Sunshine has made its Stream sink, plays a steady sine tone into it (PulseAudio's `module-sine`).
6. Records `CALM_SECONDS` (8 s) of the tone.
7. The CPU-busy stretch, the case behind B4 and B7. lumen runs in a systemd user scope of its own
   (`Delegate=yes`). For `BUSY_SECONDS` (6 s), lumen's audio threads are starved:
   - The threads named `lumen-audio*` and `cpal_alsa*` are moved into a threaded child cgroup.
   - That cgroup's CPU weight drops to 1, and the threads are pinned to the last CPU.
   - 20 busy loops run on that CPU, in a scope with CPU weight 10000.

   PipeWire's real-time `data-loop` thread is left alone, as in B7's reproducer. The rest of lumen (network,
   video) runs on. Afterwards the weight goes back to 100, and every audio thread gets all CPUs back, also one
   made during the stretch. `BUSY_TARGET=all` starves the whole lumen process instead (scope weight 1, all
   threads pinned). A cgroup's weight is used because a thread's own priority (SCHED_IDLE, nice) cannot be raised
   again without privileges.
8. Waits 2 s for the output to recover (B7's supervisor reopens a stuck output), then records `CALM_SECONDS` more.
9. Removes the null sink, the scopes and the container, whether the check passes or fails.

## What it checks

It checks two stretches of the recording: before the busy stretch, starting 1 s after the tone is first heard,
and after it, starting 2 s after the busy stretch ends. Each must have:

- **Pitch**: the loudest FFT peak (Hann window, interpolated) within 2 % of `TONE_HZ`.
- **Purity**: at least 0.9 of the energy within 2 % of `TONE_HZ`.
- **Level**: both channels louder than -40 dBFS.
- **No gaps**: the recording is cut into 10 ms windows, and each window's level is taken from the quieter
  channel. A gap is a run of windows more than 20 dB below the stretch's median, or below -60 dBFS. No gap
  may be longer than `MAX_GAP_MS` (50 ms).

The busy stretch itself is reported, not judged. A starved output is expected to drop out there. The script
prints how many ms in the busy stretch and the 2 s after were below -60 dBFS.

It also prints lumen's fps lines and how many `lumen_audio` warnings lumen logged.

Exit 0 prints `audio-check: OK: the 1000 Hz tone was found, with no gap over 50 ms`.

## Options

| Variable          | Default   | What it does |
|-------------------|-----------|--------------|
| `TONE_HZ`         | 1000      | The tone to play and look for. |
| `PLAY_HZ`         | `TONE_HZ` | The tone the Host plays. Another value is the negative control: the check must fail. |
| `CALM_SECONDS`    | 8         | Seconds recorded before and after the busy stretch. |
| `BUSY_SECONDS`    | 6         | Length of the busy stretch. 0 skips it and checks one steady stretch. |
| `BUSY_TARGET`     | `audio`   | `audio` starves lumen's audio threads; `all` starves the whole lumen process. |
| `MAX_GAP_MS`      | 50        | The longest gap allowed. |
| `KEEP_RECORDING`  | unset     | `1` keeps the recording in `target/audio-check/recording.f32` (48 kHz, 2 channels, float32). |

Play a kept recording with `pw-play --raw --rate 48000 --channels 2 --format f32 target/audio-check/recording.f32`,
or open it in Audacity as raw data.

## Requirements

- Linux with PipeWire (and `pipewire-pulse`), Docker, and a systemd user session with the cpu controller
  delegated (the default).
- `pactl`, `parec`, `systemd-run`, `taskset`, Python 3 with numpy.
- The Test host's requirements (docs/test-host.md).

## Results

Measured on this desktop on 2026-12-14 (T47), Test host Sunshine 2026.1210, lumen from main at d86242c:

- Four runs with the defaults passed. Each time the tone was at 999-1001 Hz, -9.0 dBFS on both channels, with 0.999
  or more of the energy at the tone and no gap at all (not even 10 ms) before or after the busy stretch. The 4 audio
  threads (`lumen-audio`, `lumen-audio-feeder`, `lumen-audio-output`, `cpal_alsa_out`) were starved: the sound
  stopped for about 6 s during the stretch and came back within the 2 s allowed. Video stayed at 30 fps. lumen
  logged 1 `lumen_audio` warning each run.
- Negative control (`PLAY_HZ=1500`): failed as it should, with the loudest pitch at 1500 Hz and 0.000 of the
  energy at 1000 Hz. In that run the sound came back about 6.5 s after the busy stretch, not within 2 s, and
  video also stalled during the stretch. This was seen once in four runs and is noted on B18.
- `BUSY_TARGET=all` (all of lumen starved for 6 s): failed twice. The whole Stream died, with video at 0 fps and no
  sound for the rest of the Stream. Filed as B18. Use it to check B18's fix. Since F54, lumen starts the Stream
  again, and the script waits 8 s for it. On 2026-12-25 (T139) it passed three times in a row, with no gap before or
  after.

## Why these choices

- **A null sink, not the speakers**: nothing is heard, so the check can run while the person works, and other
  sounds on the desktop do not get into the recording.
- **Silence played into the null sink**: without it the sink pauses when lumen's output closes, the recording
  stops growing, and the gap would vanish from the timeline.
- **Only the audio threads are starved by default**: this is what B7's reproducer did (SCHED_IDLE on one CPU with
  20 busy loops). SCHED_IDLE cannot be undone without privileges, and the check needs lumen to run normally
  afterwards, so a cgroup weight is used instead.
