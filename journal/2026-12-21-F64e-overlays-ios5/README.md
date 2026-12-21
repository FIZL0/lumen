# F64e: the overlays over the Stream in the iOS 5 kit (2026-12-21)

Done: everything lumen draws over the Stream is in the iOS 5 kit's look. Actions, gestures and texts are unchanged.

![Keyboard handle and Keyboard toolbar, upright](keyboard-upright.jpg)

![Keyboard handle and Keyboard toolbar, sideways](keyboard-sideways.jpg)

![Edge menu, upright, light and dark](edge-menu-upright.jpg)

![Edge menu, sideways, light and dark](edge-menu-sideways.jpg)

![Cheat sheet, Prefix hint and Stats overlay, upright](huds-upright.jpg)

![Cheat sheet, Prefix hint and Stats overlay, sideways](huds-sideways.jpg)

Each picture shows every state over a white and a black desktop.

## What was done

- Keyboard toolbar: each row is a bar of the keyboard ground, `#848c98` to `#4c5664`, with light glossy keys.
  A latched Ctrl, Alt or Super, a pressed key and ⋯ while its row is open are blue.
  The hide button is no longer lit all the time.
- Keyboard handle: a round dark overlay with gloss and a light rim.
- Edge menu: an action sheet from the bottom edge. It was a panel on the left.
  The swipe from the left edge still opens it.
  - End Stream is red.
  - Cancel is new. It closes the menu, like a tap beside it.
  - The sheet follows the device's light or dark.
  - A Host command's question is the same sheet, with Run in blue and Cancel.
- Cheat sheet, Prefix hint and Stats overlay: dark see-through overlays, drawn by the new file `crates/lumen-app/src/shell/overlay/hud.rs`.
  Black at 190 of 255, with a thin light rim, so the edge shows on a black desktop.
- Spinner beside the Stats overlay's lines while the status ends in "…" (setting up, resizing, reconnecting, switching).
  When the picture is back, the notice stays 6 s without a spinner.
- Kit additions in `crates/lumen-app/src/shell/ui/look/ios5.rs`: `action_panel` and `action_title` (split out of `action_sheet`), `glossy_grid`, `paint_keyboard_ground` and `paint_key`.

## Decisions

- Sideways, the Edge menu has two buttons per row, because one per row does not fit the height.
- More Host commands scroll. Cancel stays.
- The toolbar and the overlays look the same in light and dark, because the desktop behind them can be any colour.
- Stats lines are 13 points in the kit's font, whose digits are equally wide.
- The Cheat sheet's rows are closer together, so it fits a sideways phone with two Host commands.
- `crates/lumen-app/tests/phone_layout.rs` changed. The Edge menu's panel and dimming now run to the screen's edges.
  The two Edge menu tests check that only the ground shows outside the safe area, and that the panel reaches both bottom corners.
- `crates/lumen-app/src/server_commands.rs` changed, because it draws the Host commands' buttons.

## What failed on the way

- The first pictures showed the Stats overlay touching the right edge, upright. Fixed.
- The Cheat sheet was cut off, sideways. Fixed.
- The spec review found the light Edge menu's small titles weak on the pale gloss: about 3.3:1 at their top.
  They now sit 7 points lower, where the panel measures 4.7:1 or more over a white desktop. The kit's own
  `action_sheet` gets this too.

## Checked

- The `edge_menu`, `stats_overlay`, `phone_keyboard` and `phone_layout` tests pass.
- A unit test computes the contrast of white text on the overlay over white and black desktops. It is at least 7:1.
- Pictures looked at. Make them with `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib overlay_pictures -- --ignored`.
- `cargo test --locked --workspace` and `scripts/check-targets.sh` pass. After them only the title's spacing
  changed; the lumen-app unit tests and `phone_layout` passed again on that.

## Not verified

- On a real iPhone or Android phone: the look, and pressing a key while the row scrolls. So far only offscreen pictures.
- The spinner turning during a live reconnect.
