# F48: Settings under More: Scaling mode, Virtual display per Host, Input grab, Touch mode and Key combo prefix

Date: 2026-12-14. Branch `task/F47`.

F48 adds the rows under More in Settings that docs/ux.md asks for. Before, More held only fps, one Virtual display
switch for all Hosts, audio, clipboard sync and discovery sources.

## What changed

- **Scaling mode** (Smooth, Sharp, Whole steps). Smooth is the default.
- **Virtual display per Host**. The existing switch stays as the default. Each paired Host gets its own row with
  Default, On or Off.
- **Input grab** (Off, Fullscreen, Always). Hidden on phones, which have no Input grab.
- **Touch mode** (Trackpad, Direct touch, Touch passthrough). The last two are greyed out "Not built yet".
- **Key combo prefix** (As in input.toml, Ctrl+Alt+Shift, Ctrl+Alt, Ctrl+Shift, Alt+Shift, Ctrl+Super).

## Code

- `crates/lumen-app/src/more_settings.rs` (new): `ScalingChoice`, `GrabChoice`, `TouchChoice`, `PrefixChoice`
  and `with_prefix`. `with_prefix` replaces the prefix in input.toml and keeps its keys.
- `crates/lumen-app/src/config.rs`: new settings `scaling`, `virtual_display_hosts` (a map from Host uniqueid to
  on or off, with `virtual_display_for` and `set_virtual_display_for`), `input_grab`, `touch` and `combo_prefix`.
  An old lumen.toml loads with the defaults.
- `crates/lumen-app/src/shell/mod.rs` wires the settings into the Stream. This file was outside the brief's list.
  It is changed so the settings are not dead switches:
  - The presenter's Scaling mode is set at each Stream launch.
  - The Virtual display choice is read per Host.
  - The combo engine is built with the chosen prefix.
  - Input grab is applied at the Stream start and after the fullscreen Key combo (with the fullscreen state asked
    for, as Wayland reports the new one later). Fullscreen: on while fullscreen. Always: on. Off: left to the Key
    combo. The Key combo still toggles it in between.

## Spec review

- Fixed: the first version also turned Input grab back on when the window got focus back, which undid a Key combo
  that had turned it off; dropped. It also read the fullscreen state right after asking for the change, which
  Wayland reports late; it now uses the state asked for.
- Fixed: import order in hosts.rs (rustfmt). lumen-app as a whole is not rustfmt-clean before this task (mobile.rs,
  soft_keys.rs); left alone.
- Kept: the wiring in shell/mod.rs and the new module more_settings.rs, beyond the brief's files, so the rows do
  something.

## Decision

The Key combo prefix is stored in lumen.toml as an override. None follows input.toml. The bindings file stays the
one place for keys.

## Follow-up

- F49 builds Direct touch and Touch passthrough.

## Checks run

- `cargo test -p lumen-app`: all pass. This includes the new `tests/settings_more.rs`, which round-trips each new
  setting and loads an old file.
- The layout tests in `shell/ui/hosts.rs`: More open on a portrait phone, now with a paired Host's own Virtual display
  row.
- The offscreen GPU screenshot test `settings_screenshots` rendered desktop and phone with More open. I looked at
  both. Every row fits, and the greyed touch modes read as unavailable.

## Not verified

- A real Stream with each setting. This needs a Host, and no live check was run, because no Apollo VM is started
  under the rules. Not checked:
  - Sharp and Whole steps scaling on screen.
  - Input grab Fullscreen and Always on a real window manager (Hyprland).
  - A Ctrl+Alt prefix during a Stream.
  - Virtual display per Host against Apollo.
- Windows, macOS, iOS and Android builds. Linux only was built here.
