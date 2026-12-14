# F44 Settings per docs/ux.md

Task F44 builds the settings screen as docs/ux.md describes it. Portrait becomes three choices, and the less used
settings move under a folded "More" section.

## What changed

- `crates/lumen-app/src/portrait.rs`: new `PortraitChoice` (FollowDevice, Off, Always). It is saved in lumen.toml as
  `portrait = "follow-device" | "off" | "always"`. `Settings.portrait` is now this type.
  - An older lumen.toml with `portrait = true` reads as Always. `portrait = false` reads as the platform default,
    since phones always followed the device whatever the bool said.
- Settings screen (`crates/lumen-app/src/shell/ui/hosts.rs`): Resolution, Portrait, Codec and Bitrate up front. Frame
  rate, Virtual display, Audio, Clipboard and Find Hosts sit under a folded "More" section (egui CollapsingHeader).
  The Portrait row now shows on phones too.
- `crates/lumen-app/src/shell/mod.rs`: edited too, though it was not in the listed files, because it used the bool.
  The Portrait Key combo now flips between Off and Always. A Stream that is portrait goes Off, any other goes Always.
  The phone-turn restart for a fixed resolution now follows the Stream's choice being Follow device, not the platform.
- `GLOSSARY.md`: added "More settings".
- `docs/ux.md`: the built list shows the new rows and the More section. F44 is removed from the still-to-build list.

## Decisions

- The default is Follow device on phones and Off on computers, so nobody's Stream changes on upgrade.
- Off keeps the chosen size's own shape, as the old unchecked box did. Follow device takes the window's shape: on a
  computer, a tall window gets a portrait Stream, turned locally on Sunshine. Always asks for a tall Stream.
- The Portrait row shows on phones too, since Off and Always are real choices there.

## Checks run

- `crates/lumen-app/tests/settings_portrait.rs` (new): round trip of the three values through `to_toml`/`from_toml` and
  through `ConfigStore` save and load, the names, the old bool form, the default, the orientation for each choice, and
  the Key combo toggle.
- The existing phone-layout test in `hosts.rs` still covers the settings with More folded.

## Not verified

- The look of the settings screen on a desktop window and on a phone. There is no screenshot harness for egui screens
  here. The layout test checks only that widgets stay inside a phone's safe area with More folded.
- The More section opened on a phone is not layout-tested.
