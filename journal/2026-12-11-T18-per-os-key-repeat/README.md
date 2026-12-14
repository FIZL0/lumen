# T18: per-OS key repeat through the Key combo engine

Date: 2026-12-11. Status: reopened 2026-12-14 after F10 and F13 landed. The Linux part of the check is now run (Wayland and X11 pass); Windows and macOS are not run. This is the check F6a skipped: real per-OS keyboard repeat run through the engine.
It needed lumen-app's keyboard wiring, which is F10 (desktop milestone) and F13 (System-key grab). On 2026-12-11 it was not there:
`crates/lumen-app` had only an empty `lib.rs` and `main.rs`. So the real check could not run then.

## What changed

- `crates/lumen-input/tests/combos.rs`: 8 new tests in the section "Key repeat as each OS delivers it". Each feeds one OS's
  repeat shape through `ComboEngine`. A helper, `assert_host_balanced`, checks that the last event the Host got for every key is a key-up.
  - Windows (every held key repeats, modifiers included, only the last pressed key): through a fullscreen Key combo and the
    toggle_grab Key combo. The action runs once. The prefix's key-ups come last-pressed-first, right before the action.
    Nothing reaches the Host after it, and nothing is left down.
  - macOS (modifiers never repeat): a stats Key combo runs once.
  - Typing repeat of A: reaches the Host as 6 key-downs and one key-up.
  - Alt+Tab with repeats while Input grab is on: goes to the Host balanced.
  - Focus loss mid-repeat (Shift and A held): both are released. A later fresh press goes through.
  - Linux (Wayland, or X11 with detectable auto-repeat; modifiers don't repeat): a next_display Key combo on the
    right-hand prefix runs once.
  - X11 release+press repeat pairs: a held combo key runs its action again on each pair. This pins down why the X11
    platform layer needs detectable auto-repeat (noted on F13 in the plan).
  - Added after the spec review, which also fixed the Windows wording (only the last key pressed repeats) and noted
    that on macOS the platform layer turns modifier flagsChanged events into presses and releases.
- `crates/lumen-input/src/combos.rs` module docs: a note on key repeat. Key repeat must reach `ComboEngine::key` as more presses
  with no release between them. Windows, macOS and Wayland do this. On X11 the platform layer must turn on detectable
  auto-repeat, because X11's default release+press pairs look like fresh presses and would run a held Key combo's action again.
  This is a requirement for F10 and F13.

The repeat shapes come from the OSes' documented behaviour (Windows WM_KEYDOWN repeat, macOS flagsChanged for modifiers
with no repeat, xkb marking modifiers non-repeating). They were not recorded from real keyboards.

## The real check on Linux (2026-12-14)

- lumen-app's wiring (`crates/lumen-app/src/shell/mod.rs`, `stream_input` → `stream_key`) passes each winit `KeyboardInput` with state Pressed to `ComboEngine::key` as a key-down, whether `repeat` is set or not, after mapping the code with `shell/keys.rs`. winit turns on X11 detectable auto-repeat itself (noted in `crates/lumen-app/src/grab/x11.rs`).
- A scratch probe (not committed; it lived in the session scratchpad): a winit 0.30.13 window (filled with softbuffer so Wayland maps it) that does the same thing as `stream_key`: winit key code → lumen-input `Key` → `ComboEngine::key` with the default Bindings. It prints every winit event and the engine's outputs.
- Run in a headless sway (`WLR_BACKENDS=headless`, its own `XDG_RUNTIME_DIR`, keyboard `repeat_delay` 300, `repeat_rate` 20), so nothing touched the person's desktop. Keys came from a small Wayland virtual-keyboard client (`zwp_virtual_keyboard_v1`) that uploads the standard US keymap from `xkbcli compile-keymap`, so real evdev codes reach the window. Sequence: hold A 1.5 s; then hold Ctrl, Alt, Shift (Shift held 1.2 s), then X 1.5 s, release all.
- Wayland (winit's own client-side repeat): A gave 1 key-down, 29 repeat key-downs at 50 ms after a 300 ms delay, then 1 key-up, all sent to the Host. Ctrl, Alt and Shift did not repeat. X pressed: the engine sent the prefix's key-ups (Shift, Alt, Ctrl) and ran ToggleFullscreen once; the 24 repeats of X and all later key-ups sent nothing to the Host. The Host ends balanced.
- X11 (probe started through Xwayland with `WAYLAND_DISPLAY` unset; Xwayland's server-side repeat, winit's X11 backend): the same result, event for event. Repeats arrive as presses with no release between them, so detectable auto-repeat is on as lumen-app's grab docs say.

## Tried and dropped

- Recording a real X11 repeat sequence in the Test host's Xvfb. The image has no xdotool. Injected input (XTEST or SendInput)
  would not show the platform layer lumen-app will use anyway.
- `wtype` as the key source: it uploads its own keymap and numbers keys from 1 in the order used, so winit saw Escape/Digit1/Digit2 instead of Ctrl/Alt/Shift. It did show a modifier not repeating and a letter repeating.
- A uinput device: not used, because it would type into the person's real desktop session.

## Verification

- `cargo test -p lumen-input`: 30 pass. Clippy is clean.

## Not verified

- Windows and macOS key repeat through lumen-app. This machine is Linux; no Windows or macOS machine is reachable, and the windows-vm must not be started.
- The real lumen-app binary's stream window was not driven. It needs a Host session to reach the Stream screen; the probe does the same steps as `stream_key` instead.
- Physical keyboards were not used. Key repeat came from the compositor/X server timers with virtual-keyboard input.

## Next

A follow-up task can commit the probe as a re-runnable script. Windows and macOS repeat are left for a person.
