# F41 One-time hint at the first Stream

Task F41 adds a one-time hint at the first Stream that names the Key combo prefix. It is option A in `docs/ux.md`.
The hint shows once, and the config remembers that it has shown.

## What changed

- `crates/lumen-app/src/config.rs`: `AppConfig` gets `prefix_hint_shown: bool`. It has a serde default of false, so an
  older `lumen.toml` without the field shows the hint. `AppConfig::take_prefix_hint()` returns true only the first time
  it is called, and it sets the flag.
- `crates/lumen-app/src/shell/overlay/hint.rs` (new): draws "Hold Ctrl+Alt+Shift to see the Key combos" at the top centre
  for 8 seconds (`SHOW_FOR`). The prefix comes from the bindings, not from a fixed string.
- `crates/lumen-app/src/shell/mod.rs`: when the Stream's Started event arrives, on desktop only, the hint takes the flag
  and `lumen.toml` is saved at once. The hint hides after 8 seconds, or as soon as the prefix is held, because the cheat
  sheet takes over then. `about_to_wait` sets a redraw deadline for when the hint ends.
- `GLOSSARY.md`: new term "Prefix hint".
- `crates/lumen-app/tests/first_stream_hint.rs` (new): three tests. The hint shows once. The flag is saved and loaded
  through `ConfigStore` in a temp dir. An older config without the flag shows the hint.

## Decisions

- Phones skip the hint. Their Streams are driven by touch, and the prefix needs a hardware keyboard. A phone does not
  use up the flag either, so a later desktop Stream still gets the hint.
- The flag is saved at Stream start, not when the hint goes away. If the app crashes mid-Stream, the hint still counts
  as shown.
- `egui::Id::new` is deprecated in this egui, so the hint uses `Id::unique`.

## Checks run

- `first_stream_hint` tests: all three pass.
- clippy is clean.

## Not verified

- The hint drawn in a real Stream. That needs a live Host, and agents must not start the windows-vm Apollo container, so
  a person checks it. The check: start a first Stream on a fresh config and see the hint for about 8 seconds. Then start
  a second Stream and see no hint.
