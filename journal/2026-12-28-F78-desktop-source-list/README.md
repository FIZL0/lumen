# F78: the desktop's source list

Date: 2026-12-28. Branch `task/F78`.

On a computer, lumen's own screens now take a 2012 Mac OS X look, and the Host list is a source list at the left of
the window. This is option A of concept K4, "Source list", with the person's change: no launching apps from this UI.
Phones, iPads, the UI lab's Phone layout and windows smaller than 700 x 420 points keep the iOS 5 kit. The term is in
GLOSSARY.md as Source list.

## What changed

- `crates/lumen-app/src/shell/ui/hosts/desktop.rs` (new): the source list (MY COMPUTERS, FOUND NEARBY, SETTINGS), the
  toolbar, the status bar, the pane for a Host and the Add a computer and Forget sheets.
- `crates/lumen-app/src/shell/ui/hosts/desktop_tests.rs` (new): 13 tests.
- `crates/lumen-app/src/shell/ui/look/mac2012.rs` (new): the 2012 Mac OS X look for lumen's screens on a computer.
- `crates/lumen-app/src/shell/ui/settings/desktop.rs` (new): the Settings panes Stream, Keys, Clipboard and Finding
  computers.
- `crates/lumen-app/src/shell/ui/pair/desktop.rs` (new): the pairing sheet on a computer.
- `crates/lumen-app/src/shell/ui/hosts.rs`, `pair.rs`, `settings.rs`, `look.rs`, `look/ios5.rs`, `transition.rs`,
  `draw.rs`, `connecting.rs` and `crates/lumen-app/tests/phone_layout.rs`: small wiring changes in the shared files,
  which choose between the phone screens and the computer ones. Sheets on a computer take the Drop entry.
- `scripts/wake-check.sh` and `scripts/wake-vm-check.sh`: their clicks were at the old layout's places; they now click
  the new ones.
- `GLOSSARY.md`: Source list added; the notes on Settings screen, Host details and App choice say what a computer shows.
- `docs/ux.md`: a Source list bullet in the Built part, and computer notes on the lines that hold only for phones and
  small windows.
- `docs/checks.md`: the two Wake steps (the Wake-on-LAN group and item 8) say where the button is on a computer.
- `docs/test-host.md`: the Apollo App drop-down is a step for a phone or a small window.
- Pictures: `host-light.png` (the source list and a Host's pane, light) and `stream-settings-dark.png` (the Stream
  settings pane, dark), both in this folder.

## Decisions

- No App row and no app list on a computer. Launching apps from this UI is out, as the person asked. A Host with an App
  choice saved on this computer (in a small window, or before this task) shows `Streams <app>` with Use Desktop, because Connect still starts that
  choice. Hiding it would let Connect start an app the pane does not show.
- Finding computers is a fourth Settings entry, after Stream, Keys and Clipboard, because the mock-up had no home for it.
- Sound sits in Stream, with display and quality.
- Forget asks first, from the pane and from the status bar's −.
- No drawn red, yellow and green window buttons. The system draws the window's own buttons, and a second set would be wrong.
- The mock-up's "Apollo" and the resolution are not in the Host's line, because the Host row does not know them.

## What failed on the way

- A convex path with a full round end drew a square corner on the search field. It is replaced by egui's rounded rect.
- `scripts/wake-check.sh` and `scripts/wake-vm-check.sh` clicked at the old layout's places. They are updated.

## Verification

- Spec review: fixed on this branch were Connect's round ends, the "found nearby" count (a saved address that is off is
  not found), the gear and arrow keys closing an open Host key combos page, and the arrow keys scrolling to the row.
  These came after the live runs below and are checked by tests and pictures.
- 13 new tests in `crates/lumen-app/src/shell/ui/hosts/desktop_tests.rs`. `cargo test -p lumen-app` all passed.
- Pictures of every place, in light and dark, were looked at.
- The real app was run with `scripts/app-user.sh` against the Test host: the sheet opened, Settings opened, and a double
  click on a Host started a Stream.
- `scripts/wake-check.sh` passed whole.
- `scripts/wake-vm-check.sh` passed whole.
- `scripts/check-targets.sh`: lumen compiles for every other platform it checks.

## Not verified

- The look in a real window on macOS. The MacBook did not answer ssh (`scripts/mac-tool.sh`: asleep, or off the
  network). `scripts/mac-check.sh` takes a picture of the Host list once it does.
- Real Windows. A release `lumen.exe` was run under Wine in a headless sway: the source list and the Stream settings
  opened by a click and look as on Linux.
- A real person's judgment of the look.
