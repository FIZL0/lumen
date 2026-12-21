# F61: the Host's permissions, shown

Apollo drops refused input without a word, so a Stream looked dead where the Host only said no. lumen now reads the
`Permission` field of `serverinfo` (docs/protocol.md 9.2) and says what the Host refuses: keyboard, mouse, touch,
and the clipboard. Sunshine has no permissions and shows nothing.

## Change

- New `crates/lumen-app/src/permissions.rs` turns the bitmask into a `Refused` and the line that names it.
- A notice for 6 seconds once the Stream's picture is there, after a restart or the Portrait notice and not over
  it. It reuses `PortraitNotice`'s timing rather than a second copy of it.
- The phone's Edge menu shows the line under its title, and the desktop's Key combo cheat sheet shows it under the
  combos.
- Paste as typing is grey and takes no tap in the Edge menu and the More keys row, and grey in the cheat sheet,
  when it cannot work. By a Key combo or a Touch gesture it says why instead.
- Clipboard sync does not ask for a direction the Host refuses. Before, it asked once and stopped at the 401.
- The permissions are read once, when the Client connects. A change made in Apollo during a Stream shows at the
  next connect.

## Decisions

- Paste as typing is greyed when the keyboard is refused, not the clipboard. It sends key presses, which Apollo gates
  with `input_kbd`, so with only the clipboard refused it still works and is the one way left to get text across.
- A clipboard refused one way only is named "clipboard (to the Host)" or "clipboard (from the Host)". A refused
  clipboard is named in the line and stops Clipboard sync.
- The notice reuses `PortraitNotice`'s timing rather than a second copy of it.

## Pictures

- [Edge menu, upright](edge-menu-upright.png) and [Edge menu, sideways](edge-menu-sideways.png).
- [Cheat sheet](cheat-sheet.png) and [More keys](more-keys.png).
- [Notice, upright](notice-upright.png).

## Checked

- `cargo test -p lumen-app --test permissions`: 7 pass.
- An Edge menu unit test: the grey button takes no tap.
- The pictures were looked at.
- A More keys unit test: the same for its grey key.
- Test gate: `cargo test --locked --workspace` passes (730 pass, 8 ignored).

## On the way

- The first gate run failed to build: an ignored picture test still called the toolbar with its old arguments.
- Most of the first code edits were made with a script, against the brief's rule to use the file-editing tool. The
  result was checked by the tests, clippy and the spec review.

## Not verified

- Nothing was tried against a real Apollo Host. The Apollo test host was stopped (`scripts/apollo-host/tool.sh`: does
  not answer), and the task has it as optional, so it was not started. The tests use the synthetic Apollo serverinfo
  with changed permission bits.
- The wiring in the shell (`draw.rs`, `app_events.rs`, and the notice from `actions.rs`) has no test of its own.
