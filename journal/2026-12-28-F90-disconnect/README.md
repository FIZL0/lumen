# F90: Disconnect leaves the Stream and keeps the Host's app open

Disconnect is a new action: it leaves the Stream, goes back to the Host list, and leaves the Host's app running, so the next Connect resumes the same app. End Stream keeps its old meaning and still closes the app.

## What was done

- `Action::Disconnect` in lumen-input, bound by default to the D key (bindings name `disconnect`).
- New module `crates/lumen-app/src/leave.rs`: `Leave::End` and `Leave::Disconnect` say whether the Host's app closes when the Stream ends. The shell's `asked_to_end` flag became `leaving: Option<Leave>`. It is reset when a Stream is set up again, and once the person has chosen one way out, a second one changes nothing.
- Disconnect is in the Key combo cheat sheet, in the phone's Edge menu (second row, with its own Option icon: an arrow out of a doorway), and in the More keys panel.
- Choices: Disconnect asks no question first, as nothing is lost. It shows no "Ending the Stream…" HUD, as it waits for no `/cancel`. End Stream is unchanged.
- Two existing tests assumed "Paste as typing" was on screen in the More keys row. The extra button pushed it off, so the `extra_keys.rs` test and `phone_shots.rs` (for permissions.rs's picture) now use bindings with fewer Key combos.

## Checks

- `tests/disconnect.rs` against the mock Host: Disconnect sends no `/cancel`, and the next Stream is `/resume`. End Stream sends `/cancel`. The Edge menu button gives the action, upright and sideways. The test calls `Session::stop` with `Leave`'s answer; the window's own handler was covered by the live run below.
- Test host (`scripts/app-user.sh`, the real app in headless sway):
  - Connect (`/launch`), then Ctrl+Alt+Shift+D: back on the Host list. Paired serverinfo says `currentgame 881448767` and `SUNSHINE_SERVER_BUSY`. The Host's log has no `/cancel`.
  - Connect again: `/resume`, and pictures arrive.
  - Ctrl+Alt+Shift+Q: `/cancel`, then `currentgame 0` and `SUNSHINE_SERVER_FREE`.
  - Note: serverinfo over plain http always says free, so the state was asked over https with the Client's certificate.
- Pictures looked at:
  - `edge-menu-upright.png` (from `phone_layout`, the button upright), in this folder.
  - `cheat-sheet.png` (live), in this folder.
  - The sideways button was looked at too, but no picture of it is kept in this folder.
- Found: after a Disconnect the Host list says "streaming to someone" though nobody is streaming. This is the same bug as B54 (already open, so not filed again); its text says serverinfo's busy state only means an app is running.
- Bindings: a bindings file that already gives D to another action keeps it, and Disconnect then has no Key combo until the file gives it one (test in `lumen-input/tests/combos.rs`). Found by the spec review: the file was refused at first.
- Also from the review: a restart asked for (a resize, a lower bitrate, another display) or a drop just after Disconnect or End Stream could start the Stream again. Once the person left, the Stream now never starts again (`Leave::after`). The restart part is in the window's handler and was checked by reading only.
- Left as it is: on Apollo with a Virtual display, a resize first closes the app to change the display's size. Disconnect pressed in that moment comes too late to keep the app open.

## Not verified

- The Edge menu's Disconnect tapped on a real phone. This task did not have a phone; the button's action and picture are tested offline.
- Apollo with a Virtual display after Disconnect was not tried.
