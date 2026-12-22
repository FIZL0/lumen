# F76: icons beside the Edge menu's options

## What was done

- New file `crates/lumen-app/src/shell/ui/look/icons.rs`: the Option icons. `Glyph` names eight pictures (Power,
  Monitor, Chart, Clipboard, Lock, Rotate, Keyboard, Fit) and `paint` draws one of them. egui's fonts have no such
  symbols, so each picture is drawn with egui shapes: lines and plain fills, in the style of the iOS 5 toolbar
  icons. Each picture is one colour and 22 points square.
- `crates/lumen-app/src/shell/overlay/edge_menu.rs`: `icon(action)` gives each Edge menu action its picture. End
  Stream is a power button, Next display a monitor, Stats a chart, Paste as typing a clipboard, Ctrl+Alt+Del a
  lock, Portrait a phone in a turning arrow, and each Host key combo a keyboard. Fit picture is in the menu too;
  the brief did not name a picture for it, so it shows the four corners of a frame.
- The same file's new `icon_rows` draws the rows instead of `ios5::glossy_grid`. Each button is drawn without its
  words, then the picture at its left and the words beside it, in the button's text colour with the emboss (black
  on light, grey on a greyed-out button, white on red or under the finger). The words stay centred in the button
  as before, unless they would run into the picture: a long Host key combo name, or the narrower panel of a phone
  held sideways. Then they are centred in the space to the right of the picture. This was found by looking at the
  sideways picture, where "Paste as typing" nearly touched the clipboard. The button's screen reader label still
  carries the words.
- Formatting: `cargo fmt -p lumen-app` reformatted 30 other files in the crate, because main is not rustfmt-clean.
  Those files were put back from HEAD, and only the two files this task changed were formatted with rustfmt.
- The Host commands rows (Apollo) have no icons, because the brief did not ask for them.

## Checks

- Unit tests in `edge_menu.rs`: `every_action_has_its_own_icon` (each Edge menu action has an icon, no two are the
  same, and the keyboard is kept for Host key combos). `the_icons_stand_left_of_the_words` checks upright and
  sideways, and a long-named Host key combo: each row has a picture, left of its words and clear of them.
- Unit tests in `icons.rs`: `every_glyph_draws_inside_its_square` and `no_two_glyphs_look_the_same`.
- The existing Edge menu tap tests still pass.
- Phone screen pictures from the ignored `edge_menu_pictures` test, run as
  `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib edge_menu_pictures -- --ignored`. They come from lumen's own
  wgpu renderer at iPhone size and safe area, at 2x: `edge-menu-icons-upright-light.png`,
  `edge-menu-icons-upright-dark.png` and `edge-menu-icons-sideways-light.png` in this folder. I looked at all three:
  every icon reads, each sits left of its words, and no words are covered.
- Gate: `cargo test --locked --workspace`, run by `done`.

## Not verified

- The menu on a real phone during a Stream. Taking that picture needs an iPhone or Android phone streaming from the
  Test host, with the Edge menu opened by touch. The pictures above come from lumen's renderer at phone size, not
  from a device screen capture.
