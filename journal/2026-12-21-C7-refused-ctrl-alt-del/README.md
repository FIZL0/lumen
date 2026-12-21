# C7 Send Ctrl+Alt+Del is refused on an Apollo Host that refuses the keyboard

Result: done. Send Ctrl+Alt+Del is now refused the same way Paste as typing already was, when the Host does not let this Client use the keyboard.

## What changed

- `crates/lumen-app/src/permissions.rs`: `Refused::refuses` covers Send Ctrl+Alt+Del, and a new `why_not` gives the reason text.
- `shell/actions.rs` in lumen-app: uses `refuses` and `why_not`. A Touch gesture bound to Send Ctrl+Alt+Del shows the notice "Cannot send Ctrl+Alt+Del: the Host does not let this device use the keyboard".
- The Edge menu entry and the More keys panel entry for Ctrl+Alt+Del are grey on such a Host, as are the Key combo cheat sheet lines.
- `shell/overlay/edge_menu.rs`: unit test `a_refused_action_takes_no_tap` now expects both refused actions to be off.
- `docs/protocol.md` 9.2: one sentence on the refused actions.

The Key combo Ctrl+Alt+Shift+Delete is unchanged. The combo engine still sends its keys and the Host drops them; only the cheat sheet greys its line.

## Checks

- `cargo test --locked -p lumen-app` passed.
- Pictures of the Edge menu (both buttons grey) and the cheat sheet (both lines grey) were looked at.

## Tried and failed

- `cargo fmt -p lumen-app` also reformatted 25 unrelated files. Those were restored by name.
- With `LUMEN_SHOT_DIR` set over the whole crate's tests, the shell/overlay pictures unit test and `tests/permissions.rs` both write `edge-menu-upright.png`, so the picture seen was the not-refused one. It was redrawn with `--test permissions` alone.

## Not verified

- The More keys Ctrl+Alt+Del grey was not seen in a picture. It is scrolled off the right edge in the shot. It goes through the same `refuses`, and the unit test there covers only Paste as typing.
- The notice from a Touch gesture was not seen in the running app. No test drives `LumenApp::run_action`.
- No live check against a real Apollo Host. The offline tests use the serverinfo fixture.
