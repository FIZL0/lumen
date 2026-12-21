# F64a: the iOS 5 kit (2026-12-21)

Done: the shared pieces in `crates/lumen-app/src/shell/ui/look.rs` are drawn in iOS 5's look, so the Host list, the Settings screen and the pairing sheet change together.

![Kit page beside iFizBox's own iOS 5 screen, light](kit-beside-ifizbox-light.jpg)

![Kit page beside iFizBox's own iOS 5 screen, dark](kit-beside-ifizbox-dark.jpg)

## What was done

- The look follows iFizBox's Theme > Style > iOS 5. Light is Classic. Dark is Gunmetal, iFizBox's default dark palette under iOS 5.
- Function names in `look.rs` are kept, so the screens that call them did not change their code.
- New files in `crates/lumen-app/src/shell/ui/look/`:
  - `ios5.rs`: colours, vertex-coloured meshes, the font, segmented control, bar button, pointed back button, alert, action sheet, skeleton row paint and the large spinner.
  - `motion.rs`: reduce motion. iOS reads UIAccessibility, macOS reads NSWorkspace, Windows reads the client area animation setting, Android reads the animator duration scale, and Linux reads gsettings `enable-animations` once per launch.
  - `fonts/`: Liberation Sans Regular and Bold, under SIL OFL 1.1, with the LICENSE committed. Adds about 0.8 MB to the app.
- Pictures in this folder:
  - `kit-alert-and-action-sheet.jpg`
  - `screens-light.jpg` and `screens-dark.jpg`
- None of the reference pictures in `ref/iphone4-ios5` or `ref/teehanlax` are committed.

## For F64b to F64e

- Use `look::nav_bar` with its own left and right buttons when a screen leaves no space above the bar.
- `title_bar` and `back_bar` cover the 4 points that screens leave above.
- The Host list's nav bar still scrolls away with the list, because `hosts.rs` puts it inside the scroll area. That file belongs to F64b.
- Take `safe` from `ui.max_rect()` before drawing the page. Then pass it to `sheet`, `ios5::alert` and `ios5::action_sheet`.
- Ready to use: `ios5::segmented`, `ios5::bar_button`, `ios5::glossy(Gloss::Dark)`, `ios5::spinner(ui, true)` and `Group::skeleton`.
- `shots::draw_as` draws a picture in light or dark at any scale.
- Kit pictures: `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib kit_pictures -- --ignored`

- For F64d: the spinner changes every 80 ms but asks for every frame, because `draw.rs` ignores delayed repaints
  (only a zero delay redraws). Once it honours them, `ios5::spinner` can use `request_repaint_after`.

## Decisions

- A skeleton row's greys are a step stronger than iFizBox's `--placeholder` colours: its dark one is nearly the
  table's own colour.
- Sheets are a pinstriped panel with a black edge, like an iOS 5 form sheet. They are not the navy alert, so the dark text and the groups in them stay readable.
- Messages use a pale yellow box, which is iFizBox's warning row.
- Rows get a faint blue under a mouse pointer. iOS had no hover, but lumen is for desktops first.
- `Icon::Back` is removed. The pointed button says Back.
- egui's fade at the end of a scroll area is off. It smeared the pinstripes.
- Offscreen pictures now blend the way the app's window does, not in sRGB.
- `tests/phone_layout.rs` changed. The ground and nav bar now run edge to edge, so outside the safe area only the ground may show. The check looks at its repeating stripes.
- The `settings.rs` test now expects the switch to be 77 points wide. It was 56.
- `scripts/iphone-check.sh` had two faults, both fixed and checked on 3x offscreen pictures:
  - The PIN reader took the new light grey Cancel button for the PIN. It read 5105 for 4821.
  - It missed white words on glossy buttons.

## What failed on the way

- `cargo fmt` reformatted files outside the task. Those were restored.
- The first nav bar moved its Ui up 4 points, which left the safe area. It was fixed.
- The pressed row did not show in a picture, because egui drops a press after 0.8 s.

## Checked

- `cargo test -p lumen-app` passes, for the unit tests and `phone_layout`.
- `scripts/check-targets.sh` passes. It compiles for Linux, iOS, Android, Windows and macOS.

## Not verified

- On a real iPhone, Android phone, Mac or Windows machine: the look, the reduce-motion reading (it is only compiled there) and `scripts/iphone-check.sh` end to end on the phone.
- Known leftover: the drop-down lists on Settings are still egui's small ones. F64c replaces them.
