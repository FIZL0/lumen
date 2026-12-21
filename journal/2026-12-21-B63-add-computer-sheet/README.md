# B63: Add a computer has a Cancel and the iOS 5 look (2026-12-21)

Done: the Add a computer sheet has a bar with Cancel, the address sits in a grouped row, and the buttons use the iOS 5 kit. This includes B57, the restyle that was folded into B63.

![Add a computer on a phone, light: empty, typed, keyboard up and empty, keyboard up with an address kept from a failed Pair, before the fix](before-390x844-light.jpg)

Before, light. Each picture is four states: empty, typed, keyboard up and empty, and keyboard up with an address kept from a failed Pair. The keyboard is a grey block drawn 336 points high, not a real one.

![Add a computer on a phone, dark, before the fix](before-390x844-dark.jpg)

![Add a computer on a phone, light, after the fix](after-390x844-light.jpg)

![Add a computer on a phone, dark, after the fix](after-390x844-dark.jpg)

![The real app in a headless sway at 608 x 1080: opened again after Esc, the failed Pair's message, opened again with the address selected, typed over](real-app.jpg)

## What was done

- Add a computer sheet (`shell/ui/hosts.rs`, `add_sheet`):
  - A sheet bar with the title and Cancel (`look::sheet_bar`).
  - The address is in a `look::group` row with a bold label. The field has no box of its own (the row is its box), and the text is centred.
  - Pair is blue. The other two buttons are light grey.
  - The hint is now "e.g. 100.64.1.7". The row has a label, and the note under it says a name works too.
  - The note uses the kit's style.
  - Cancel, Esc, Back and a tap beside the sheet close it and clear the address.
  - On opening, any address still there is selected (`select_all`). The field's undo history starts empty.
- Host list (`shell/host_list.rs`): a successful Pairing clears the address.
- `scripts/iphone-check.sh` (found by the spec review): it tapped and read the address 38 points under the word Address. The field is now beside that word, so it taps and reads there (`ocr line Y [X]`).
- Tests and pictures are in their own file, `shell/ui/hosts/add_sheet_tests.rs`.
- The bar, the table and the pinstripes are kit pieces that the pairing sheet already uses. The blue and light grey buttons are kit pieces too.

## Compared with iFizBox

- The light grey and blue buttons match its `ios5-buttons.css` (`--i5-light`, `--i5-blue`): a hard split at half height, 8px corners and a black border.
- In its dark theme iFizBox keeps an action sheet's plain buttons light grey too (`--i5-light`). The kit's grey buttons stay light in dark, as they do on the Host list and the pairing sheet.

## Failed on the way

- Failing on main before the fix: `cargo test -p lumen-app --lib add_sheet` gave 4 failures, using only the new tests added on main:
  - `the_address_is_centred_in_its_row`: "-6 points off the middle".
  - `cancel_is_in_the_bar_and_closes_the_sheet`: no "Cancel" on screen.
  - `escape_back_and_a_tap_beside_close_the_sheet_and_clear_the_address`: after Escape the address was still "desk-pc".
  - `after_a_failed_pair_typing_replaces_the_address`: "desk-pcnew-pc" instead of "new-pc".
- The first Cancel test pressed and released in frames a second apart. egui does not count that as a tap. The test frames are now 0.3 s apart.

## Decisions

- A failed Pair still returns to the Host list, where its message is. It does not reopen the sheet by itself, because the sheet would cover the message. The address is kept and selected the next time the sheet opens.
- A Pairing the person cancelled works the same way.
- A tap beside the sheet clears the address too, since it closes the sheet the way Cancel does.

## How to make the pictures

`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib add_sheet_pictures -- --ignored`

## Checked

- Unit tests (`cargo test -p lumen-app --lib add_sheet`): 4 failed on main before the fix. After the fix all 4 pass, and `ui::hosts` has 14 passed.
- Real app (`scripts/app-user.sh`, window tall): Esc, a failed Pair ("bad-pc"), typing over it, and Cancel all worked with real key and mouse events.
- `scripts/iphone-check.sh`'s own text reading, on the sheet drawn at the iPhone's 3 pixels a point (dark) with "100.78.173.102:57989" typed: it found Address and Pair and read the address exactly.

## Not verified

- A whole run of `scripts/iphone-check.sh` on the iPhone: only its text reading was checked, on a drawn picture.
- On a real phone with its own soft keyboard. No Android phone was connected. An emulator shows up in adb, but this task did not start it. No iPhone build was made.
- The keyboard's text reaches the field as the same egui events the tests send. That was not seen on a device.
- Android's Back was tested as the key event it arrives as, not on a device.
