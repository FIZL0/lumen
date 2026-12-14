# F40a: the stats overlay in three steps (F40)

## Why

The rest of F40 is the stats overlay in three steps, per option A in `docs/ux.md`: Off, one line, and full. The overlay used to be one line on or off.

## Did

- `crates/lumen-app/src/stats.rs`: added `StatsLevel` (Off, OneLine, Full, with `next()`, which steps Off → One line → Full → Off), and `overlay_lines()`, which returns the lines the overlay draws for a level.
- The shell keeps a `stats_level` in place of the `show_stats` flag, keeps the bitrate asked of the Host from launch, and keeps the size · codec (decoder) text apart from the status line (`codec_text`), so Full still names the codec when the status says something else.
- `overlay::stats` draws the lines `overlay_lines()` returns.
- 8 tests in `crates/lumen-app/tests/stats_overlay.rs` pass.
- Spec review: drops showed twice in Full (fixed: once, in the first line); the codec came only from the status line (fixed: `codec_text`); received fps, IDR asks and audio lost on a third Full line were not asked for, so they were taken out and filed as a follow-up.
- Clippy is clean on lumen-app.

## Decisions

- One line keeps today's form (fps · ping · drops · decode ms · latency), with the Stream's status appended, so status messages such as "Ending the Stream…" still show.
- "Loss" stays as frames dropped, since there is no packet-loss counter.
- The bitrate shown is the one asked of the Host. It is requested, not measured, and it is left out when it is 0.
- Full is: the one line, then size · codec (decoder) · bitrate · Host ms, then the status only when it differs from the codec text.

## Tried and failed

Nothing.

## Not verified

- The overlay's look on a live Stream. That needs a Host streaming, and the only Host here is the windows-vm container, which agents must not start. There is no headless egui screenshot harness in lumen-app.
- A person should press the stats Key combo three times on a Stream and see one line, then two lines, then nothing.
