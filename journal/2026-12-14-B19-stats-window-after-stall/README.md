# B19: Stream stats after a CPU stall

After lumen was starved of CPU, the per-second Stream stats printed absurd rates. The stats ticker in
`session.rs` was a tokio `interval`, and its default `MissedTickBehavior::Burst` fires every missed tick at
once. Each of those windows was only a few microseconds long.

## What I did

- Moved the ticker and the window start into a small `StatsWindows` in `session.rs`. It measures windows with
  tokio's clock, so a paused-clock test can drive it.
- Set `MissedTickBehavior::Delay`. After a stall, one tick fires and closes the window that spans the stall.
  The next tick comes a full second after that one.
- Test `session::tests::window_after_a_stall_reports_a_sane_rate`: runs on a paused clock, stalls for 5.5 s,
  and checks that every later window is at least 0.5 s long and reports at most 60 fps for 30 frames. To get
  the paused clock, I added tokio's `test-util` feature as a dev-dependency of lumen-app.

## Before (main's ticker behaviour, Burst)

- The unit test fails on Burst: `a window of 0ns gives 0.0 fps received` (session.rs:709).
- `BUSY_TARGET=all scripts/audio-check.sh` on the old behaviour: after the busy stretch came five `0.0 fps`
  lines in a row (the missed ticks firing at once), then `75.3 fps received` on a 30 fps Stream. On this run
  the Stream was also dropped (B18's report) and the check failed on recording length. This run had no line
  above 1000. The person's 36710.7 fps comes from a burst window that held a frame, and on this run the burst
  windows held none.

## After (Delay)

- The unit test passes.
- `BUSY_TARGET=all scripts/audio-check.sh`: `audio-check: OK`, no fps line above 1000, and one `0.0 fps`
  line for the window that spans the stall. Next comes `58.9 fps received` over a full window, which is the
  frames the Host had queued arriving at once: a real rate, not a broken window. After that it holds a steady
  30.0.

## What failed

- The first after-run broke at the busy stretch with `taskset: failed to get pid N's affinity: No such
  process`: the script's `taskset -a` raced against a lumen thread that had ended. A second run passed. Filed
  as T51.

## Not verified

none
