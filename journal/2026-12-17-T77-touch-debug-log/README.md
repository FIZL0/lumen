# T77: touch debug log for the long-press-then-drag question

R32 found that on the iPhone rig a long press followed by a drag sends no left press, though lumen-input does
it right (`long_press_then_first_move_past_slop_drags_without_tick`). The suspicion: the shell stamps each
touch with `Instant::now()` when it handles it, so if iOS hands over Started and Moved in one batch the hold
collapses to a few milliseconds.

## What I did

- `crates/lumen-app/src/shell/touch.rs`: `TouchTrackpad::touch_at` writes one debug line per touch update
  (`touch phase=Started id=7 x=100.0 y=200.0 time_ms=1000`) and `tick_at` one per tick (`tick time_ms=1500`),
  under the log target `touch` (`TOUCH_LOG_TARGET`). Only phase, finger id, window position and time: nothing
  secret. They show at `LUMEN_LOG=debug` (Android: `adb shell setprop debug.lumen.log debug`); at the default
  warn level nothing is written.
- `crates/lumen-app/tests/touch_log.rs`: captures the log through a tracing subscriber and checks the four
  lines of Started, tick, Moved, Ended, and that warn level writes none.

How to read the answer: in a press-hold-move run, compare `time_ms` of the finger's `phase=Started` and its
first `phase=Moved`. About 800 apart (with a `tick` line between) means the shell sees the hold, and the bug is
elsewhere; a few ms apart means the events were batched and the shell must use the platform's own event
timestamps. `time_ms` is when the shell handled the update, not when the finger moved, so the log alone cannot
tell a short hold from a batched one: read it only against a press whose hold is known, like the rig's.

## Not verified

- The rig run on the iPhone itself: the brief leaves it to a person. On iOS lumen logs to stderr, which
  only Xcode's console (or `simctl launch --console-pty` on a simulator) shows; `scripts/iphone-check.sh`
  does not collect lumen's own log, and setting `LUMEN_LOG` there needs the Xcode scheme. Filed as T82
  (low) to make the log readable from the rig.
- Nothing tried that failed. `touch.rs` already had an import order rustfmt would change; left alone, as it
  is not this task's.
