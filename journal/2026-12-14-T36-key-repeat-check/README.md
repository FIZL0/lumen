# T36: key-repeat check as a re-runnable script

Date: 2026-12-14. Follows T18 (per-OS key repeat). T18 ran this check by hand in a scratch probe. T36 turns that probe into a script that anyone on a Linux machine can run again. Linux only; Windows and macOS are still not run.

## What changed

- `scripts/key-repeat-check.sh [wayland|x11|both]` (new): runs the check on Linux and exits 0 when every mode passes.
  - Builds the probe with `--locked` into the repo's `target/`.
  - Compiles the standard US keymap with `xkbcli compile-keymap --layout us`.
  - For each mode it starts its own headless sway (`WLR_BACKENDS=headless`, `WLR_LIBINPUT_NO_DEVICES=1`, pixman renderer, a private `XDG_RUNTIME_DIR` from `mktemp`, keyboard `repeat_delay` 300 and `repeat_rate` 20). Xwayland runs only for x11.
  - Wayland: the probe runs with `WAYLAND_DISPLAY` set.
  - X11: the probe starts through `swaymsg exec` with `WAYLAND_DISPLAY` unset, so winit uses its X11 backend on Xwayland.
  - The virtual keyboard holds A for 1.5 s, then Left Ctrl, Left Alt and Left Shift (1.2 s), then X for 1.5 s, and releases all.
  - Logs go to `target/key-repeat-check/`.
  - It never touches the person's desktop: no uinput, its own runtime dir, and the sockets are removed at the end.
  - It exits 2 and names the tool if sway, swaymsg, xkbcli or Xwayland is missing.
- `scripts/key-repeat-probe/` (new): a cargo workspace of its own, so it is not in the test gate. It has its own `Cargo.lock`, started from the main one so shared crates match (winit 0.30.13).
  - `key-repeat-probe` is a winit window (softbuffer fill so Wayland maps it). It does what lumen-app's `stream_key` does: winit key code, then lumen-app's own `shell/keys.rs` map (included with `#[path]`, so it is the real map and not a copy), then `ComboEngine::key` with the default Bindings. Presses and repeats go in as key-downs.
  - It exits when Left Ctrl is released. It checks that A repeated in winit (2 or more repeats) and that every press reached the Host plus one key-up; that the actions run are exactly `[ToggleFullscreen]`; that X never reached the Host; and that the Host ends holding no key. It prints `RESULT PASS` or `RESULT FAIL: why`.
  - `vkbd` is the `zwp_virtual_keyboard_v1` client from T18. It uploads a keymap file and plays the steps `d:CODE`, `u:CODE` and `s:MS`.
- The T18 probe was found still in an old session scratchpad and was the starting point. It now asserts instead of only printing.

## Results (run 2026-12-14 on this machine)

- Wayland: PASS. X11: PASS.
- A gave 25 presses (24 repeats) and 1 release in winit. At the Host it gave 25 key-downs and 1 key-up.
- Ctrl, Alt and Shift did not repeat.
- X gave 25 presses (24 repeats).
- The engine sent the Host Ctrl, Alt and Shift down. On X it then sent the key-ups Shift, Alt, Ctrl and ran ToggleFullscreen once. Nothing came after.
- Run twice: the first run failed before the fix below, the second passed.
- `cargo clippy` on the probe is clean.

## Tried and failed

- The first version waited for the window's `FOCUS true` before typing. On Wayland that never came: the headless seat has no keyboard until the virtual keyboard is created, so focus arrives only after. The script now waits for the window to open, and the virtual keyboard waits 0.8 s before its first key. X11 passed either way.

## Not verified

- Windows and macOS key repeat. This is a Linux-only machine, and the windows-vm must not be started.
- The real lumen-app binary's Stream window. It needs a Host session, so the probe uses lumen-app's key map and the same `ComboEngine` call instead.
- Physical keyboards. Repeat comes from sway's and Xwayland's timers with a virtual keyboard.
- Another Linux machine. The script needs sway, swaymsg, xkbcli and Xwayland.
