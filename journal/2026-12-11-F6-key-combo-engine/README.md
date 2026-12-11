# F6: lumen-input key combo engine

Date: 2026-12-11. Pure logic, no platform code. Files in `crates/lumen-input`, commit c94ff07 on
branch task/F6.

The Client turns keyboard and touch input into Host input. A Key combo is the prefix keys plus a
bound key; it runs a lumen action and never reaches the Host. The engine is platform-neutral: it
takes key events and returns what to send to the Host and what the app should do. Wiring to the
real keyboard and to the system-key grab on each OS is lumen-app's job and is not in this task.

## What changed

- `src/keys.rs`: platform-neutral `Key` enum (letters, digits, F1-F12, navigation, punctuation,
  left and right modifiers), with case-insensitive names and aliases (Esc, Del, Return, LeftWin, ...).
  `Modifier` is Ctrl, Alt, Shift and Super; either side counts. `KeyEvent` carries a key and its
  press or release.
- `src/action.rs`: `Action` with toggle_grab, fullscreen, quit, next_display (switches the Host
  display), stats, paste_as_typing, ctrl_alt_del and portrait.
- `src/combos.rs`: `ComboEngine`. The prefix held (exactly the prefix modifiers, no others) plus a
  bound key runs its action. First, every key the Host holds gets a key-up, last pressed first, so
  the prefix never sticks on the Host; the combo key never reaches the Host; key repeat fires once.
  While Input grab is on, every other key goes to the Host, Super and Alt+Tab included. While it is
  off, Super stays with the local system, as in moonlight-qt. When grab drops (the toggle combo,
  `set_grabbed(false)`, or `focus_lost`), every key the Host holds gets a key-up. A key-up is sent
  only for a key the Host was told is down, so later physical releases send nothing. ctrl_alt_del
  is sent by the engine itself as Host key events. `run_action` is shared by key combos and gestures.
- `src/bindings.rs`: the default prefix is Ctrl+Alt+Shift. Defaults: Z toggle_grab, X fullscreen,
  Q quit, N next_display, S stats, V paste_as_typing, Delete ctrl_alt_del, R portrait. The letters
  follow moonlight-qt where it has the action; it uses D for minimize, so next display took N. A
  TOML file with `[combos]` (a prefix list, then `action = key`; `"none"` unbinds) and `[gestures]`.
  Overrides merge with the defaults; a missing file means the defaults. Errors: invalid TOML, an
  unknown section, action, key, modifier, gesture or command (the error lists the valid names),
  wrong type, empty prefix, a modifier as the combo key, two actions on one key (both names are
  given), and toggle_grab unbound (it is the only way out of Input grab).
- `src/gestures.rs`: `Gesture` (two-finger tap, three-finger tap, three-finger swipe up, down, left
  or right) maps to a `TouchCommand` (Click left, middle or right, or an Action). Defaults: two-finger
  tap right click; three-finger tap middle click; swipe up stats; swipe down paste_as_typing; swipe
  left and right next_display. Gesture recognition itself is left to the touch layer.
- `tests/combos.rs`: 18 tests. They cover every default combo, right-hand modifiers, partial and
  extra modifiers not triggering, an unbound key with the prefix passing through, key repeat, toggle
  grab, pass-through of Super, Alt+Tab, Alt+F4 and Super+D while grabbed, Super staying local without
  grab, release of every held key on grab drop, on the ungrab combo and on focus loss, gestures
  through the engine, TOML overrides, the conflict error, the unknown-name errors, invalid bindings,
  and the key name round trip. The run takes 0.00 s.

## Decisions

- The engine owns the grab state and reports ToggleGrab, so the app grabs the platform keyboard to
  match.
- `focus_lost` leaves the grab state to the caller.
- toml 0.9 with no serde derive. The table is walked by hand so that errors are clear.
- The bindings file location on disk is the app's choice.

## Tests

- `cargo test -p lumen-input`: the 18 tests in `tests/combos.rs` pass in 0.00 s.

## Failed and changed

- The first release order followed the enum order. It was changed to reverse press order, so the
  last key pressed is released first.

## Not verified

- Wiring to the real keyboard grab and the system-key grab on each OS. This is lumen-app's job.
- Which actions the app actually implements (fullscreen, the stats overlay, portrait). That is later
  work.
