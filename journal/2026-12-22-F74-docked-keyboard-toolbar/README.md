# F74: the Keyboard toolbar stays docked at the bottom

Done: the Phone Stream's Keyboard toolbar stays on screen while the soft keyboard is hidden. It sits above the home indicator. When the keyboard opens, it moves up with the keyboard. The old round Keyboard handle is gone.

PHONE CHECK: passed (2026-12-22) on the iPhone 15 Pro with `scripts/iphone-check.sh all`.

## What was done

- `overlay::extra_keys::show` always draws the toolbar rows. Its bottom comes from `soft_keyboard::toolbar_bottom`: the screen bottom minus the keyboard height, at most the safe area's bottom. With no keyboard, the row sits on the safe area's bottom.
- Deleted the Keyboard handle (`shell/overlay/handle.rs`, F42), `Tap::Handle`, its arm in `shell/phone_keys.rs`, and `hud::paint_round`. The toolbar's keyboard button, at the right end of the row, opens the keyboard instead.
- `MobileKeys::toggle_more` opens the More keys row with the keyboard hidden too. Hiding the keyboard still closes the row and clears latched modifiers.
- `scripts/iphone-check.sh` taps the docked row's keyboard button (1113, 2388 in screen pixels) instead of the handle.
- Docs: `ux.md`, `iphone.md`, `checks.md` and `mobile.md` follow. `GLOSSARY.md` now describes the Keyboard toolbar, and the Keyboard handle entry is removed.

## Decisions

- The handle is removed because the docked toolbar's keyboard button does the same job.
- The ⋯ button works with the keyboard hidden because it sits on the docked row.
- The `KeyboardHandle` type in `mobile_keys.rs` is no longer drawn. It is left in place for cleanup task C9 (filed), so this diff does not touch other tasks' files.

## Checked

- `cargo test -p lumen-app --lib extra_keys`: 12 passed. New tests cover the docked row above the home indicator (upright, insets 59 top and 34 bottom, one row 44 high from y 766 to 810 of 844, ⋯ opening a second row that stays docked) and the row moving up with the keyboard (keyboard heights 20, 120 and 336).
- `cargo test -p lumen-app --test phone_keyboard`: 12 passed. The ⋯ test now expects ⋯ to open with the keyboard hidden.
- Rendered pictures (the ignored `extra_keys_pictures` test, wgpu, 3x). The toolbar is docked above the home indicator when hidden, and sits on the grey keyboard stand-in when shown. Sideways, the buttons stay clear of the side cutouts.
- Real iPhone 15 Pro (2026-12-22): `scripts/iphone-check.sh all` with `TEST_HOST_BIND` set to this desktop's LAN address. It passed. The Linux-built IPA was used because the Mac did not answer. The Host decoded the typed text "lumen-iphone-001252", with 34 pointer moves and 2 button events.

Stream with the keyboard hidden, toolbar docked at the bottom:

![Stream on the iPhone with the keyboard hidden](iphone-keyboard-hidden.png)

Stream after the script tapped the docked keyboard button, toolbar on top of the iOS keyboard:

![Stream on the iPhone with the keyboard shown](iphone-keyboard-shown.png)

Rendered pictures, upright when hidden and shown:

![Upright, keyboard hidden](extra-keys-upright-hidden.png)

![Upright, keyboard shown](extra-keys-upright-shown.png)

Rendered pictures, sideways when hidden and shown:

![Sideways, keyboard hidden](extra-keys-sideways-hidden.png)

![Sideways, keyboard shown](extra-keys-sideways-shown.png)

## What failed

- The first `scripts/iphone-check.sh all` over Tailscale failed at pairing: "No pairing request is waiting after 30s". The phone showed the PIN, but its request never reached the Test host.
- The rerun on the LAN address passed. This is not a lumen change.

## Not verified

- Android phone: not run. The iPhone run covers the same shared egui code. The Android navigation bar inset was not checked by hand.
- Sideways on a real phone: only the rendered pictures were checked.
- Apollo host: not run, since there is no protocol change.
- The full gate runs in `agent-runner done`.
