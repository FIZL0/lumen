# F44 Settings per docs/ux.md

Task F44 builds the settings screen as docs/ux.md describes it. Portrait becomes three choices, and the less used
settings move under a folded "More" section.

## What changed

- `crates/lumen-app/src/portrait.rs`: new `PortraitChoice` (FollowDevice, Off, Always). It is saved in lumen.toml as
  `portrait = "follow-device" | "off" | "always"`. `Settings.portrait` is now this type.
  - An older lumen.toml with `portrait = true` reads as Always. `portrait = false` reads as Follow device.
- Settings screen (`crates/lumen-app/src/shell/ui/hosts.rs`): Resolution, Portrait, Codec and Bitrate up front. Frame
  rate, Virtual display, Audio, Clipboard and Find Hosts sit under a folded "More" section (egui CollapsingHeader).
  The Portrait row now shows on phones too.
- `crates/lumen-app/src/shell/mod.rs`: edited too, though it was not in the listed files, because it used the bool.
  The Portrait Key combo flips between the saved setting and its opposite: away from the setting it goes back to it;
  at the setting, a portrait Stream goes Off and any other goes Always.
  The phone-turn restart for a fixed resolution now follows the Stream's choice being Follow device, not the platform.
- `GLOSSARY.md`: added "More settings".
- `docs/ux.md`: the built list shows the new rows and the More section. F44 is removed from the still-to-build list.

## Decisions

- The default is Follow device on every platform. Why: a computer's window is usually wide, so Follow device keeps it
  wide as before; a tall window now gets a tall Stream (on Sunshine the picture is turned here instead of a squeezed
  wide desktop).
- Off means never portrait: always a wide Stream, however the device is held or whatever fixed size is chosen. Why: the
  review found that with Off meaning "keep the size's own shape", Off did nothing on a phone with Resolution Follow
  window, so two of the three choices looked the same. Always asks for a tall Stream.
- The Portrait row shows on phones too, since Off and Always are real choices there.

## Checks run

- `crates/lumen-app/tests/settings_portrait.rs` (new): round trip of the three values through `to_toml`/`from_toml` and
  through `ConfigStore` save and load, the names, the old bool form, the default, the orientation for each choice, and
  the Key combo toggle. `off_keeps_a_fixed_tall_size_wide` checks that Off keeps a fixed tall size wide.
- The existing phone-layout test in `hosts.rs` still covers the settings with More folded.
- `settings_with_more_open_fit_a_portrait_phone` (`hosts.rs`, new): the opened More section stays inside an iPhone-sized
  safe area and shows more widgets than the folded one. To open More from tests, `settings_ui` now calls
  `settings_ui_more(ui, s, narrow, more_open: Option<bool>)`. Storing egui's CollapsingState under the header's id from
  the test did not work: the id did not match the header's, since egui salts it internally. The test uses the header's
  `.open()` instead.
- `settings_screenshots` (`hosts.rs`, new, GPU, ignored by default): renders the settings with the real egui wgpu
  renderer to PNGs: desktop folded, desktop with More open, phone folded, phone with More open. Run with
  `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib settings_screenshots -- --ignored`. Looked at: four rows up front
  with Portrait showing Follow device / Off / Always as three buttons, and More folded below them. Opened, More lists
  frame rate, Virtual display, audio, clipboard and Find Hosts, indented. The phone layout stacks names over controls
  below the status bar inset.

## Review

A spec review found the following, fixed on this branch:

- The default and the old `portrait = false` reading (see Decisions).
- Off did nothing on a phone with Resolution Follow window (see Decisions).
- The Key combo lost Follow device for the rest of the Stream after one press on a phone (now it flips back, see What changed).

It also found that More lacks Scaling mode, Virtual display per Host, Input grab, touch mode and the Key combo prefix
from docs/ux.md. Those settings do not exist yet, so they are filed as F48.

## Not verified

- The settings on a real device's screen (a phone and a desktop window in the running app) were not looked at. The
  offscreen renders use the same egui code and renderer, but not the platform window, DPI scaling or fonts of a real
  device.
- The Portrait Key combo and Follow device turning on a real phone were not run. That needs a phone streaming from a
  Host.
