# B21: the busy-restart notice stays readable after the picture is back

Date: 2026-12-15. Branch `task/B21`.

T57 found that the Busy-restart notice in the App shell went away too fast to read. This journal records the before and after on the Test host, and the fix.

## The bug

- The status line "This computer was too busy and the Host dropped the Stream: starting it again…" showed for only about 0.3 s. It was still fading in. Then the new Stream's start set the status to the codec line, which the Stats overlay does not draw when it is off (the default).
- Found by T57.
- Why F54's check missed it: F54's check was `BUSY_TARGET=all scripts/audio-check.sh` (lumen live-check, which has no window) plus a unit test of the restart decision (StreamRestarts) in tests/stream_restart.rs. Neither looks at what the window draws, or for how long. T57 was the first run of the window path.

## Before (main branch code, reproduced)

- Ran T57's [restart-window.sh](../2026-12-15-T57-busy-restart-window/restart-window.sh) on a release build of the main-branch code, against the Test host (Sunshine container `lumen-test-host-t57`, not windows-vm).
- [status_shots.py](status_shots.py) measures the result. It compares the top-left 420x160 corner of each screenshot after the busy stretch with the one before it.
- lumen log (UTC): restart at 16:57:16.558 ("the Host dropped the Stream while this computer was busy; starting it again"). Decoder open at 16:57:16.705.
- Screenshots: only one shows the status, at 16:57:16.695 (0.14 s after the restart). It is faint and still fading in: [before-1-restarting.png](before-1-restarting.png). The next, at 16:57:16.871, has none: [before-2-gone.png](before-2-gone.png).
- FAILS the check. The status must stay at least 2 s after the picture is back.

## The fix

- stats.rs: a `StatusNotice` with `busy_restart()`, `picture_back(now)`, `showing(now)` and `until()`. `NOTICE_FOR` is 6 s. `with_notice(lines, notice)` puts a showing notice on top of the Stats overlay's lines, whatever the stats level, once.
- shell/mod.rs: a busy drop sets the notice and the status to its text. The Stream's start ("the Stream started", a new info log line) starts its 6 s. Each frame drops the notice once its time is up. The event loop wakes for a redraw at that time, as the one-time prefix hint does with `hint_until`.
- The words stay the same ("…starting it again…"). A first version changed them to "…it started again" once the picture was back; the spec review flagged that as not asked, so it was taken out and the window check run again.
- overlay/stats.rs: `show()` takes the notice.
- Unit tests in crates/lumen-app/tests/stream_restart.rs:
  - shows until the picture is back, as one line, not two;
  - stays 0 s, 2 s and just under 6 s after the picture is back with the Stats overlay off, and is gone at 6 s;
  - shows on top of the full Stats overlay;
  - a second start does not make it last longer.
- `cargo test -p lumen-app --test stream_restart --test stats_overlay` passed.

## After (this branch, same script)

- lumen log: restart at 17:04:14.923. "the Stream started" at 17:04:15.055.
- The status is in every screenshot from 17:04:15.243 to 17:04:21.100 (38 screenshots). It is gone at 17:04:21.272, about 6.0 s after the picture is back. PASSES (at least 2 s).
- The first after-run (with the reworded line, 16:59) gave the same timing: shown from 0.06 s before to 6.0 s after "the Stream started".
- [after-1-2.7s-after-start.png](after-1-2.7s-after-start.png): fully drawn and readable.
- [after-2-6.0s-after-start.png](after-2-6.0s-after-start.png): the last one with the status.
- [after-3-gone.png](after-3-gone.png): the status is gone.
- The picture is live meanwhile. Screenshots 30, 45 and 60 are different files (the xclock ticks).

## Second landing

- The first `done` did not merge: the merge's gate ran out of memory (the linker was killed while building `stats_overlay`), not a code fault. It was parked as wip/B21.
- Its two code commits were cherry-picked onto the new main. GLOSSARY.md clashed with F55's new entries; both were kept.
- `cargo test -p lumen-app --test stream_restart --test stats_overlay` passed again (9 and 9). The window check was not run again: the code is the same.

## Not verified

- Apollo. Agents must not start windows-vm, and the Test host is Sunshine.
- X11, and Windows, macOS, iOS and Android windows. Only a headless sway on Wayland was used.
- A real busy computer. The busy stretch was a starved cgroup on one CPU, as in T57.
- Whether 6 s is the right length for a person. It was picked a little shorter than the prefix hint's 8 s. A person may want it changed.
