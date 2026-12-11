# T18: per-OS key repeat through the Key combo engine

Date: 2026-12-11. Status: parked (blocked). This is the check F6a skipped: real per-OS keyboard repeat run through the engine.
It needs lumen-app's keyboard wiring, which is F10 (desktop milestone) and F13 (System-key grab). Neither is built:
`crates/lumen-app` has only an empty `lib.rs` and `main.rs`. So the real check cannot run yet.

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

## Tried and dropped

- Recording a real X11 repeat sequence in the Test host's Xvfb. The image has no xdotool. Injected input (XTEST or SendInput)
  would not show the platform layer lumen-app will use anyway.

## Verification

- `cargo test -p lumen-input`: 30 pass. Clippy is clean.

## Not verified

- Real keyboard repeat per OS through lumen-app's wiring. That waits on F10 and F13.
- Windows and macOS on real hardware. This machine is Linux and macOS is not available.

## Next

When F10 and F13 land, run the real check through lumen-app's keyboard wiring, and then close T18.
