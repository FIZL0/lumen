# B34: X11 with Input grab on, the Host got every relative mouse move twice (2026-12-17)

## Before (main's code, this worktree before any change)

`scripts/desktop-check.sh` on the unchanged code: 46 pass lines and one failure, the one T83 found:

    pass: Xvfb: with Input grab on, the Host got relative mouse moves (sum 80, -60)
    FAIL: Xvfb: the moves add up to 40 right and 30 up, as sent (got 80, -60)

## Cause, narrowed

`xi2-grab-probe.py` (here; `uv run --no-project --with xcffib python -I xi2-grab-probe.py OWNER GRAB`, on an Xvfb
of its own) is one XI 2.3 client with a raw motion selection on the root for the master devices, as winit makes
it, that sends three XTEST moves:

- no grab: one raw event per move;
- a core pointer grab with `owner_events` on (what winit's `set_cursor_grab(Confined)` does): two per move,
  same device (2), same source (4), same time;
- the same grab with `owner_events` off: one per move.

(The probe prints the valuator values wrongly, xcffib's parse of them is off; only the counts and times count.)

winit's `DeviceEvent` carries no event time, so lumen cannot drop the copy (a real second move of the same size
looks the same), and lumen cannot change winit's grab (with `owner_events` off winit would get no XI2 button
events through a core grab).

## Fix

`crates/lumen-app/src/shell/x11_motion.rs`: while grabbed on X11, lumen opens a second X connection, selects
raw motion on the root there, and reads it on a thread (poll(2) on the connection, a stop flag checked every
10 ms). A client that does not hold the grab gets each raw event once. Each move is rounded to whole pixels as
winit's were, and the batch goes to the shell as `UserEvent::RawMotion`; the shell ignores winit's
`MouseMotion` while the reader runs. When the connection cannot be made (no XInput 2.1, say), it logs a warning
and winit's motion is used as before. Other platforms: `RawMotion::start` gives `None`, nothing changes.

Unit tests (offline): the valuator mask reading and rounding (`raw_delta`).

Spec review: it found a fraction carry I had added (sub-pixel moves summed across events) that changed rounding
beyond the bug, so it was taken out; the reader's stop wait went from 50 to 10 ms (ending Input grab joins the
thread), and a second grab-on keeps the running reader instead of reopening it. `scripts/check-targets.sh`
(iOS, Android, Windows, macOS checks) passed; its first run showed dead-code warnings on the non-Linux targets,
fixed by building `raw_delta` only for Linux and tests.

## After

`scripts/desktop-check.sh` with the fix: `== desktop-check: OK`, 47 pass lines, among them

    pass: Xvfb: with Input grab on, the Host got relative mouse moves (sum 40, -30)
    pass: Xvfb: the moves add up to 40 right and 30 up, as sent (got 40, -30)

and the Wayland part still `the moves add up to 40 right and 30 up, as sent (got 40, -30)`; clicks and scroll
pass on both.

## Not verified

- A real X session with a window manager on real hardware: there is none on this machine (Hyprland here and on
  the T490). Measured on Xvfb only.
- The Xwayland Stream of desktop-check (sway's Xwayland) has no mouse step, so the fix there is not measured.
- The doubled scroll on Xvfb (XTEST wheel: a real button 4/5 plus an emulated scroll motion) is not this bug and
  is unchanged.
