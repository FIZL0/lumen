# F68: Shift on the Extra-keys row, Home to PrintScreen in the More keys panel (2026-12-21)

Done: the Extra-keys row has a latching Shift, between Ctrl and Alt. The More keys panel has Home, End, PgUp, PgDn, Insert, Delete and PrintScreen. It works on the iPhone: the Host got every key, each one down and up.

## What was done

- Extra-keys row: Shift latches like the others. A second tap unlatches it. With Shift latched, a typed capital presses Shift once, not twice.
- More keys panel: Home, End, PgUp, PgDn, Insert, Delete and PrintScreen come after the Key combo buttons and before F1 to F12. They take the latched modifiers, so Shift+End works.
- Code: ExtraKey::Shift, MoreKey::Nav and NAV_KEYS in crates/lumen-app/src/mobile_keys.rs. The overlay and shell/phone_keys.rs needed no logic change.
- phone_shots::more_keys draws the toolbar for the pictures.
- Tests are in crates/lumen-app/tests/phone_more_keys.rs: each panel key, Ctrl+Shift+Esc in either latch order, Shift+arrows, Shift+panel keys, Ctrl+Shift+T, and pictures on an upright phone, checked to stay within the two rows above the Soft keyboard. phone_keyboard.rs is updated for the longer panel. The drawing test in shell/overlay/extra_keys.rs checks that every panel button can be scrolled wholly into view. The pictures are in this new test file, not phone_layout.rs, so tasks on that file do not clash.

## Decisions

- The nav keys come before F1 to F12, because they are used more than the F-keys. The Key combo buttons keep the first place that docs/ux.md gives them.

## What failed on the way

- cargo fmt -p lumen-app reformats 17 or so unrelated files that are not rustfmt-clean. They were restored.
- The first picture of the panel's end showed a gap after F12. It was egui's rubber band caught mid-spring, not a bug. The picture now waits for the spring to settle.

## Checked

- All lumen-app tests pass.
- iPhone 15 Pro, upright, Stream from the Test host (Sunshine), over the LAN address, as the phone's Tailscale was off. scripts/iphone-check.sh's sign and phone steps passed with this build. The phone step typed its string and the Host decoded it.
- The Host's debug log then showed Ctrl+Shift+Esc as one chord (key codes A2, A0, 1B, modifiers 03 on Esc), then Home, End, PgUp, PgDn, Insert, Delete, PrintScreen, Shift+Right, and Ctrl+Shift+T typed on the Soft keyboard. Each key went down and up. Picture: iphone-upright.jpg.
- Picture of the drawn toolbar: drawn-upright.png.
- The Mac was off, so the app was built on Linux with journal/2026-12-21-B38b-stream-lag/ios-linux-build.sh.
- Afterwards the phone's lock was released and the Test host was removed. lumen stays installed on the iPhone, as after every iPhone check.

## Not verified

- The app as Xcode builds it: the Mac did not answer.
- A real Android phone. It is the same shared code, but it was not part of this check.
- What a desktop does with these keys: the Test host has no input device, so it only logs them.
