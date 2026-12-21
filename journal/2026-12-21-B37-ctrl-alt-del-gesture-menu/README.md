# B37 Ctrl+Alt+Del works from a Touch gesture and the Edge menu

Result: fixed. A Touch gesture bound to Send Ctrl+Alt+Del, and a new Ctrl+Alt+Del button in the phone's Edge menu, send the same keys as the Key combo.

## The report

On main, Ctrl+Alt+Del did nothing from a Touch gesture or the Edge menu. The Key combo worked.

## Why it is obvious

Reproduced: obvious. In `LumenApp::run_action` in `crates/lumen-app/src/shell/actions.rs`, the arm `Action::SendCtrlAltDel` only logged `"{action} is not available yet"`, under the comment "Not built yet", so nothing was sent. `edge_menu::actions()` filtered the action out. A wrong line one can point to. No failing run on main was made, as the new tests call a function main does not have.

## The fix

- `ctrl_alt_del(engine, keyboard)` in `shell/actions.rs` runs the action through `ComboEngine::run_action`, the Key combo's own path, which first sends a key-up for each key it still holds down on the Host, and turns the output into packets. `run_action` sends them.
- The Edge menu no longer filters the action.
- `shell::actions` is now a public module, and `phone_shots::edge_menu_action` taps a menu button by its label, both so the integration test can reach them.

## Tests

`crates/lumen-app/tests/edge_menu.rs`: a two-finger tap bound to the action, a tap on the menu's button, and a held key let go first. Each checks exact packets. The tests call `ctrl_alt_del` directly: the one-line call from `run_action` needs a window and a session, so no test runs it.

## Known limits

- When an Apollo Host refuses the keyboard, the Ctrl+Alt+Del button is not grey (Paste as typing is). The menu's line naming the refused keyboard is still shown. Same on the ⋯ panel and cheat sheet before this task. Filed as C7.

## Not verified

- On a phone against a real Host. The packets are checked offline, as the task asks.
  Tried: the iPhone 15 Pro was free, but its build needs the Mac, and `ssh mba` timed out (Tailscale: offline, last
  seen a day ago). `adb devices` listed no Android phone.
- Windows' secure screen reacting to it.
