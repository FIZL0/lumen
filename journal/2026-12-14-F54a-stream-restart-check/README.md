# F54a: the rest of F54 (live check of the Stream restart)

F54 landed the restart code and its unit tests (`crates/lumen-app/tests/stream_restart.rs`). It was marked
"part" because its session ended while the live check, `BUSY_TARGET=all scripts/audio-check.sh`, was still
running. That run also left the Test host container `lumen-test-host-audio` behind, so the next run refused to
start ("already exists"). This task removed the leftover container with `scripts/test-host/down.sh`. Only this
slot was running, so nothing else was using it. Then it ran the check.

## Run 1: `LUMEN_LOG=info BUSY_TARGET=all scripts/audio-check.sh`, unchanged script

- 8 s at 30 fps. Then the busy stretch. Then `the Host dropped the Stream: this computer was too busy to answer
  it for 5.9 s; starting it again`, and a second `streaming 1280x720 H.264` line.
- After that came 13 one-second windows at 30 fps.
- live-check printed `OK: 667 frames decoded in 30.0 s ... started again 1 time(s) after the Host dropped it`.
- **The Stream comes back with video**, which is what F54's check asks for.
- The audio part failed: `after the busy stretch: 1 gaps over 50 ms: 2710 ms at 16.96 s`. The script checked the
  sound from 2 s after the stretch. lumen only notices the drop 2 s after it runs again (B18). The new launch
  takes about 2.7 s more. Sound and pitch were right after that (1002.2 Hz, -10.9 dBFS).

## Change

- `scripts/audio-check.sh`: with `BUSY_TARGET=all`, the check now waits 8 s after the busy stretch before it
  checks the sound, not 2 s. The Host drops the Stream, and lumen restarts it before the sound comes back.
- With `BUSY_TARGET=audio` it still waits 2 s, as before.
- The time it checks after the stretch is still `CALM_SECONDS`. The Stream just runs longer.

## Run 2

This was the same command, with the change.

- Exit 0: `the Host dropped the Stream ... for 5.7 s; starting it again`, then a second Stream start.
- live-check printed `OK: 846 frames decoded in 36.0 s ... started again 1 time(s)`.
- The sound after the busy stretch (23.0-31.1 s): 1001.7 Hz at -9.0 dBFS, 0 gaps.
- The script printed `audio-check: OK`.

## Not verified

- The app window path (`shell/mod.rs`: the "starting it again" status, then the restart at the size the Stream
  had). The code is the same decision as live-check's (`StreamRestarts::after`). No check here drives the winit
  window through a Host drop. A person would need to load their computer for about 6 s during a Stream.
- Apollo (Windows Host): not checked. Agents must not start the `windows-vm` container. The Test host is
  Sunshine.
