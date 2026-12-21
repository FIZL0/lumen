# F64c: Settings and the pairing sheet in the iOS 5 kit (2026-12-21)

Done: the Settings screen and the pairing sheet are drawn with the iOS 5 kit from F64a, and so is the one-time PIN form. The drop-down lists on Settings are now lists of their own, which replaces egui's small ones.

![Settings on a phone, light: first screen, whole page, Resolution list and Touch list](settings-390x844-light.jpg)

![Settings on a phone, dark: first screen, whole page, Resolution list and Touch list](settings-390x844-dark.jpg)

![Settings on a 1280 x 800 screen, light, with the Resolution list](settings-1280x800-light.jpg)

![Settings on a 1280 x 800 screen, dark, with the Resolution list](settings-1280x800-dark.jpg)

![Pairing on a phone, light: making the PIN, PIN ready, the one-time PIN form, and pairing with the one-time PIN](pairing-390x844-light.jpg)

![Pairing on a phone, dark: making the PIN, PIN ready, the one-time PIN form, and pairing with the one-time PIN](pairing-390x844-dark.jpg)

![Pairing on a 1280 x 800 screen, light: making the PIN, PIN ready, the one-time PIN form, and pairing with the one-time PIN](pairing-1280x800-light.jpg)

![Pairing on a 1280 x 800 screen, dark: making the PIN, PIN ready, the one-time PIN form, and pairing with the one-time PIN](pairing-1280x800-dark.jpg)

## What was done

- Settings screen (`shell/ui/settings.rs`):
  - ON/OFF switches.
  - Short choices (Portrait, Scaling mode, Codec, Colour, Input grab) are segmented controls in their row.
  - Long choices (Resolution, Frame rate, Touch, Key combo prefix) show their value and a chevron. A tap opens a list of its own, with a checkmark on the chosen one and a pointed back button, "Settings".
  - Escape or Back goes from a list to Settings, then to the Host list.
  - The bitrate slider has a round knob and a value that can be typed.
  - No setting was added, removed or renamed.
- Pairing sheet (`shell/ui/pair.rs`):
  - A nav bar with the title and Cancel on the left. The Cancel button at the bottom is gone.
  - The PIN in four boxes, then a spinner line, "Waiting for the computer…".
  - The steps are a grouped table. Tapping the address row copies the address.
  - On the very first Pairing, lumen makes its client certificate before it asks the Host to pair, because the Host refuses a PIN typed before that. Until then the boxes hold a grey skeleton row and the line says "Making a PIN…" (`Pin::Making`, `UserEvent::PinReady`).
- One-time PIN form: two fields in a grouped table.
- New pieces in the kit (`shell/ui/look.rs` and `shell/ui/look/ios5.rs`):
  - `look::checkmark`.
  - `look::sheet_bar`, a nav bar with Cancel in a sheet.
  - `ios5::paint_digit_box`.
  - `ios5::paint_placeholders`, split out of the skeleton row.

## What failed on the way

- `look::back_bar` first took the button's text. That clashed with F64b's edit beside it in `look.rs`, so it is back as it was, and a list draws its own bar with `look::nav_bar`.

## Decisions

- Touch and Frame rate are lists, because "Touch passthrough" and "Match this screen" do not fit a segment on a phone.
- A tap in a list keeps the list open, as iOS 5 does.
- The open list is kept in egui's memory, so `hosts.rs` needed no change.
- The skeleton is tied to the real wait, the client certificate on the first Pairing, not to a made-up delay. So it needed small changes outside the task's files: `shell/mod.rs`, `draw.rs`, `host_list.rs`, `app_events.rs`, `home_indicator.rs`, `config.rs` (`has_identity`), and lumen-crypto (`ClientIdentity::is_stored`).
- After the first Pairing, the PIN shows at once.

## For F64d

- Settings lists are pushed screens too (`open_list` in `settings.rs`), so they want the same push move.

## How to make the pictures

`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib -- --ignored settings_pictures pair_screen_pictures`

## Checked

- New unit tests in `settings.rs` and `pair.rs`:
  - A list opens and takes a choice. Escape and the back button go one step back.
  - The PIN is not drawn while it is made, and the sheet keeps its size when it comes.
  - Cancel works in every state, and a tap beside the sheet does nothing.
  - Everything fits a phone.
- `scripts/iphone-check.sh`'s PIN reader reads 4821 off the dark 3x picture and nothing off the skeleton.

- `cargo test --locked --workspace` passes, with `settings_portrait`, `settings_more` and `chroma_setting` unchanged. It passes on a trial merge with main (F64b in it) too.
- `scripts/check-targets.sh` passes on that trial merge: Linux, iOS, Android, Windows and macOS compile.
- After the spec review, two fixes followed: the certificate's event names its PIN, so a Pairing given up cannot show the next one's PIN early, and step 1 has space around its two lines. The lumen-app and lumen-crypto tests ran again after them; the other platforms' compile did not.

## Not verified

- On a real iPhone, Android phone, Mac or Windows machine: the look and the touch.
- How long the skeleton shows on a phone's first Pairing, and a first Pairing against a real Host with it.
