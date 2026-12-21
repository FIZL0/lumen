# F69: the person's own Host key combos (2026-12-21)

Done: the person adds, names, changes and deletes their own Host key combos (Super+D, Alt+F4) on the Settings screen. They send them from the More keys panel, the Edge menu, or on a desktop with the prefix and a digit. The iPhone check was not run; it is F69a.

## What was done

- Model and saved form: crates/lumen-app/src/host_combos.rs. A combo is stored as `[[settings.host_combos]]` with a name and keys, such as `Super+D`.
- Pages: shell/ui/host_combos.rs, opened from Settings > Input.
- Buttons: extra_keys.rs and edge_menu.rs in crates/lumen-app/src/shell/overlay/. A section for them is in combo_sheet.rs there.
- Sending: ComboEngine::send_chord and key_for_chord in lumen-input. Ctrl+Alt+Del now uses send_chord too.
- Tests: crates/lumen-app/tests/host_combos.rs, and unit tests beside the code.

## Decisions

- Keys are tapped, not typed, since a phone's Soft keyboard has no Super or F4.
- A modifier alone is allowed. Super opens the Start menu.
- Own combos come first in the More keys panel, because the person made them to have at hand.
- Latched modifiers are dropped, and the combo goes alone, as with Ctrl+Alt+Del.
- The brief did not say how a desktop chooses a combo from the Cheat sheet. So prefix + digit sends it, counting down from 0. Apollo's Host commands count up from 1, and they differ per Host. A Host command run with its digit does not ask, so one digit must not mean Super+D on one Host and Sleep on another.
- The eleventh combo and on have no digit.
- Delete does not ask.
- A combo is not grey when the Host refuses the keyboard, as with Ctrl+Alt+Del and the F-keys.

## What failed on the way

- The Edge menu reachability test missed the last button once the menu had two combos more. It dragged the rows only 8 times. It drags 12 times now. The menu itself was right.

## Checked

- All lumen-app and lumen-input tests pass.
- scripts/check-targets.sh passes: Linux, iOS, Android, Windows and macOS compile.
- Pictures looked at: settings-pages.jpg (list, add, edit) and in-a-stream.jpg (Edge menu, Cheat sheet, More keys).
- The iPhone app built on Linux, since the Mac did not answer. It was signed, and the Test host started. Then the session reached its context limit, so the phone was never touched. The Test host was removed again.

## Not verified

- On the iPhone 15 Pro: adding Super+D, sending it in a Stream, and seeing it in the Host's log (F69a).
- Prefix + digit in a live desktop Stream. Only the engine and the digit choice are tested offline, not the window's key handling. Filed as a follow-up.
- A real Android phone.
- What a real desktop does with the keys.
