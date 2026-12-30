# B160a: on a computer, the 2012 Mac look at every window size

Result: fixed. Checked by tests, by pictures and in the real app on Linux; not in a real window on Windows or macOS.

Date: 2026-12-30
Branch: task/B160a

## Bug

On a computer, a window under 700 x 420 points got the phone's iOS 5 kit and its screens, not the 2012 Mac look.
A computer's small window then showed "My computers" and the phone's Host list instead of the Source list.

Cause: `mac2012::fits` tested the window's size against `LEAST` (700 x 420). The look followed the window, not the device.

## Reproduction (before the fix)

Run on main's code, with `fits` left untouched:

    cargo test -p lumen-app --lib small_window

6 of 7 tests FAILED, e.g. `a_computer_has_the_desktops_look_at_every_size_with_all_in_reach ... FAILED`, which
reports "the list at [400.0 300.0]" with the phone's "My computers".

After the fix all 7 pass, and 2 more that were added after the spec review. Pictures: before.png (before the fix) and after.png (after the fix).

## What changed

- `crates/lumen-app/src/shell/ui/look/mac2012.rs`: the size rule is gone; a computer always has the Mac look. `side_width` (220 to 160 points when small) and `search_width` added.
- `crates/lumen-app/src/shell/ui/hosts/desktop.rs`: under 640 points wide the list and the pane show one at a time; `‹ List` in the toolbar goes back; `second_click` for the double click.
- `crates/lumen-app/src/shell/ui/hosts/small_window_tests.rs` (new): the 9 small-window tests.
- `crates/lumen-app/src/shell/mod.rs`: `PHONE_LAYOUT_IN_TEST`, a per-test switch for the Phone layout. Phone unit tests used to count as phones only because their screen was small.
- Test tweaks in `crates/lumen-app/src/shell/ui/hosts.rs`, `hosts/add_sheet_tests.rs`, `hosts/desktop_tests.rs`, `shell/ui/pair.rs`, and `crates/lumen-app/tests/host_forgot_us.rs`, `transitions.rs` and `phone_layout.rs` (now given an iPhone's or iPad's safe area, since they are phones' tests).

## Decisions

- Going small shows the pane if the person had chosen something, else the list.
- The pane ignores clicks for the rest of the double-click time (0.3 s) after a row opened it. A second click cannot then hit something in the pane; it does what the Host's button does.
- With the list alone, lumen's message (e.g. "Paired with ...") shows above it.
- If the chosen Host vanishes, the list comes back rather than another Host's Connect.
- Kept: a screen with a safe area counts as a phone's, since no computer reports one.

## Checks

- Tests at 400x300, 500x700, 699x419 and 1000x700.
- The UI lab's Phone layout at 1000x700.
- Sizes down to 1x1 (no crash, no minimum).
- Pictures of all four sizes looked at, in light and dark.
- The real app in a headless sway (`scripts/app-user.sh`, real-window.png): its window at 700x320, 608x1080 and
  960x1080 keeps the Mac look; a click shows the pane, it stays when the window grows, `‹ List` goes back, and a double
  click in the list alone starts a Stream from the Test host. (Before the arrow key fix below, which only a test checks.)
- Spec review: found that a Host chosen with the arrow keys lost its pane when the window got small. Fixed, with a test.

## Not verified

- A real window on Windows and macOS: this desktop runs Linux, and the code has no platform difference.
- Settings panes and sheets in small windows: B160b, not done here.
