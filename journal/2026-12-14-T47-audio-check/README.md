# T47: Audio check: record lumen's sound instead of listening

Date: 2026-12-14. Branch `task/T47`.

T47 replaces listening for a sound with a recording. The Audio check plays a tone through a Test host Stream,
records what lumen plays, and checks the recording with an FFT. Nobody has to listen. It covers the case behind
B4 and B7: the desktop is busy and the audio stops.

## What changed

- `scripts/audio-check.sh`: the Audio check. It is a Live check, run by hand, and not part of the test gate.
  It starts its own Test host (container `lumen-test-host-audio`, base port 61989), records the sound and checks it.
- `docs/audio-check.md`: how the check works, its options, its requirements and its results.
- `GLOSSARY.md`: added **Audio check**.
- B18 filed: the Stream dies for good after all of lumen is starved for 6 s.

## How the recording is made

- A PipeWire null sink on this machine receives lumen's output. lumen is pointed at it with `PIPEWIRE_NODE`.
  A backstop moves any lumen sink input that lands somewhere else.
- Silence is played into the null sink with `pacat`. Without it the sink pauses when lumen's output stops, and
  the gap vanishes from the recording.
- `parec` records the monitor of the null sink.
- The Stream's sink gets a 1000 Hz tone from PulseAudio's `module-sine`.

## The busy stretch

The timeline is 8 s calm, 6 s busy, 2 s recovery, then 8 s calm. In the busy stretch lumen's audio threads are
starved. They are moved into a threaded child cgroup with CPU weight 1, pinned to the last CPU, with 20 busy
loops beside them. Afterwards the weight goes back to 100 and all CPUs are given back. Video and network keep
running. `BUSY_TARGET=all` starves the whole process instead.

## What the check looks for

Before and after the busy stretch, the recording must show:

- pitch within 2 % of 1000 Hz;
- at least 0.9 of the energy at the tone;
- both channels above -40 dBFS;
- no gap longer than 50 ms. A gap is 10 ms windows more than 20 dB below the median, or below -60 dBFS.

The busy stretch itself is reported, not judged.

## What failed along the way

- `chrt` and SCHED_IDLE, as in B7's reproducer, cannot be undone without privileges. `chrt -o -p 0` gave
  "Operation not permitted" (RLIMIT_NICE is 0). So cgroup weights are used.
- The first design starved the whole process. Run 1: the busy loops outlived `timeout`, which killed only the
  `sh` parent. The loops kept running until cleanup stopped their scope, so lumen stayed starved. The fix stops the
  busy scope with `systemctl`.
- Run 2, with the loops stopped properly and the weight and CPUs confirmed back: the whole Stream still died. Video
  stayed at 0 fps and there was no sound after the stretch. This is B18. The default became starving only the audio
  threads.
- Without the silence feed, the recording was 23.4 s for a 25 s timeline.

## Result

Measured on this desktop (PipeWire 1.6.12, 16 CPUs), Sunshine 2026.1210 Test host, lumen from main at `d86242c`.

- Runs 3, 5 and 6 (defaults) all passed. The tone was at 999.0-1001.3 Hz, at -9.0 dBFS on both channels, with
  0.999-1.000 of the energy at the tone. There were no gaps before or after. During the busy stretch and the 2 s
  after it, 5870-5990 ms were below -60 dBFS, so the starving worked. Video stayed at 30 fps. Each run logged 1
  `lumen_audio` warning.
- Run 4, the negative control `PLAY_HZ=1500`, failed as it should: pitch 1500 Hz, 0.000 of the energy at 1000 Hz.
  In that run the sound came back about 6.5 s after the busy stretch, and video stalled for about 6 s during the
  stretch, although only the audio threads were starved. This was seen once in four runs and is noted on B18.
- Spec review fix: a recording that ends before the planned end of the check now fails, instead of hiding a gap
  at its end. Run 7, with the final script and defaults, passed the same way as runs 3, 5 and 6 (1000.2 and
  1000.8 Hz, -9.0 dBFS, no gaps).
- Cleanup was checked after the runs. No `lumen-audio-check` units, cgroups, PulseAudio modules or containers were
  left.

## Cleanup

- The null sink, the scopes and the container are removed whether the check passes or fails.

## Not verified

1. Only this desktop was run. Other machines, plain PulseAudio, and no systemd user session were not tried.
2. The busy stretch is a model of "the desktop was busy". It is not the person's real load. Whether it matches what
   the person heard in B4 and B7 is not known.
3. The one slow recovery (run 4) was not reproduced or explained. It is noted on B18.
4. No real Host was used. The rules forbid the windows-vm, and the check runs only against the Test host.
