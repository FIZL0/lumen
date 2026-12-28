# F84: lumen remembers its window size and fullscreen across runs

Result: lumen now keeps the window's size and fullscreen state between runs on Linux, Windows and macOS, saved in `window.toml` in the config folder. Checked on Linux under a private headless sway 1920x1080 on Wayland and under Xwayland; Windows and macOS were compiled only, not run. On Wayland lumen segfaults on every window close after the state is saved, an existing bug filed as B67 that the unmodified main build also shows (3 of 3).

## Task

lumen always opened a 1280x800 window. Remember size and fullscreen across runs on Linux, Windows and macOS; ignore on phones; do not remember position.

## What was done

- `crates/lumen-app/src/shell/window_state.rs`: `WindowState` holds the file contents and the rules; `WindowMemory` holds the open window's copy.
- The state goes in `window.toml` in the config folder, apart from `lumen.toml`, so a broken window file cannot stop the settings from loading.
- It is saved when the window is asked to close, and when the event loop exits (for example Cmd+Q). That exit hook is a one-line edit in `app_events.rs`, which was not on the task's file list.
- `crates/lumen-app/tests/window_state.rs`: offline test, 6 tests pass.
- Sizes are logical points, not pixels. While fullscreen or maximized, the last ordinary size is kept to go back to. Maximized is remembered on Windows and macOS only; on Linux the window manager decides.
- Sizes under 200x150 or over 16384 are ignored; the rest of the file is still used. The opening size is capped to the largest screen now.
- The UI lab (`lumen --lab`) does not use this; it sizes its own window.
- Lumen opens as it was when closed. Ending a Stream leaves fullscreen, so closing after that opens windowed.

## Checks

- Wayland, private headless sway: first run 1280x800, resized to 1500x900, closed. Second run opened 1500x900, made fullscreen, closed. Third run opened fullscreen, left fullscreen, and was 1500x900 again. Fourth run opened 1500x900. With `size = [5, 99999]` in the file it opened 1280x800.
- X11 (Xwayland): 1500x900 came back; a saved `fullscreen = true` opened fullscreen and was kept at close. X11 closes cleanly.
- `scripts/check-targets.sh` passed: Linux, iOS, Android, Windows and macOS compile.

## Known limit

On X11, fullscreen set by the window manager's own shortcut (not lumen's Key combo) is not seen by winit, so it is saved as an ordinary window of the screen's size.

## Not verified

- Windows and macOS were compiled but not run.
- Fullscreen set by the Key combo in a real Stream, then a close. Fullscreen came from sway or from the saved file instead.
- A screen with a scale other than 1 (only in the offline test).
- The person's own Hyprland session.
- Whether a Stream now starts only once at the remembered size; no Stream was run.

## Spec review

It asked that fullscreen also survive ending the Stream before closing lumen. Not done here: the task's check is that lumen
opens as it was left, and it was left windowed. Opening the Host list fullscreen in that case would also leave no key to get
out of it. The choice is part of F85. Remembering maximized was not asked by name; it is kept because without it the
remembered size is wrong on Windows.

## Follow-up

F85: a feature task for a way into and out of fullscreen on the Host list, since the Key combo works only in a Stream.
