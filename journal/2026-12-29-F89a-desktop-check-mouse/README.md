# F89a: desktop check for Mouse when grabbed

## Change

- `scripts/desktop-check.sh` now expects the F89 setting. Before, it expected relative moves by default. The check does not set `grab_mouse` for the first (Wayland) Stream, so the default Absolute applies, and the script asserts that the lumen.toml the pairing wrote says `grab_mouse = "absolute"`.
- From the second Stream on, the check sets `grab_mouse = "relative"` in lumen.toml between Streams, and the later Streams keep it. The expectations for those Streams are relative moves summing to 40, -30, and no absolute positions.
- Removed a stale comment in the script saying moves arrive doubled on Xvfb (B34, fixed 2026-12-17).
- `docs/checks.md`: a checklist bullet for Mouse when grabbed (F89), the T81 entry says that since F89 it needs `grab_mouse = "relative"`, and a dated F89a entry.

## Decisions

- Relative is set from the second Stream on, rather than adding a Stream. The run stays as short as it was.
- Xwayland then runs with relative too, but it has no mouse steps. Its check is keys only, as before.

## Checked

- First full run: desktop-check: OK, exit 0.
  - First (Wayland) Stream, Absolute: the Host got 6 absolute positions, the last at 1000,510 of 1919x1079 (start 960,540, so 40 right and 30 up), 0 relative moves, a left click and a scroll.
  - Second (Wayland) Stream, Relative: relative moves sum to 40,-30, 0 absolute positions, a click and a scroll. The first-Stream hint did not show.
  - Xvfb Stream, Relative: relative moves sum to 40,-30, 0 absolute positions, a click and a scroll.
- Second full run, with the second Stream's mouse lines tagged "Relative:": desktop-check: OK, exit 0, 59 pass lines.

## Tried and failed

- None.

## Not verified

- Absolute on X11 (Xwayland and Xvfb).
- The pointer leaving the window for a second window or screen while grabbed.
- The person's own Hyprland.
