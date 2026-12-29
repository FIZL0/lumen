# B132a: the next display Key combo goes round every display of a Foundation-Sunshine Host (2026-12-28)

Outcome: fixed. The next display Key combo goes round every display of a Foundation-Sunshine Host, not only two.

## Reproduced

On main's code, before the fix, the new unit test `goes_round_three_displays_when_the_streamed_one_is_not_listed`
failed. Three displays were listed, with the streamed one left out of each list:

- got: left, middle, left, middle
- wanted: left, middle, right, left

## The fix

- `HostDisplays` (new module crates/lumen-app/src/host_displays.rs) replaces `next_display` in
  crates/lumen-app/src/session.rs. It remembers the Host's displays over a Stream.
- `ask_displays_before` (crates/lumen-app/src/shell/stream.rs) asks `/displays` as the Stream's setup begins. It runs
  in a task of its own: the Stream does not wait for it, and an error only leaves the list empty.
- A display missing from the list during the Stream is the one the Host chose. So a Host set to stream a non-primary
  display works too.
- The streamed display is put back at its place. Another missing display is dropped. A new display comes in where the
  Host lists it.
- crates/lumen-app/src/shell/actions.rs was named in the task, and needed no change.

## Why the list can be stale

Read in Foundation-Sunshine's own source (src/nvhttp/display_control.cpp): on Windows it repeats a `/displays` answer
for 3 s. So a quick second press gets the list from before the switch. That list has the current display in it and
the earlier one missing. `HostDisplays` goes on by what it knows
when the same answer comes again. On Linux and macOS it marks no display primary.

## After

- The 11 unit tests in crates/lumen-app/tests/next_display.rs pass.
- The live check on the Foundation test host passes, 1 -> 2 -> 1. The second run had the
  check waiting 4 s first, past Foundation's 3 s cache of `/displays`.
- The log shows "the Host's displays before the Stream count=2" 23 ms after setup began. The Stream started about
  185 ms after that.

Picture: `journal/2026-12-28-B132a-next-display-three/fix-before-after-again.png`.

## Decisions

- Ask at the Stream's start, not wait for the answer.
- Without that list (it failed, or came after the first press), the order is learned from later lists. All displays are still reached,
  though the first round may skip one.
- The check script now fails when lumen did not get both displays before the Stream.

## State left

The VM is stopped, and its disk is kept on the T490. Docker,
which `up` had started, is stopped again.

## Not verified

- Three real displays. The VM has two, so three is checked by unit tests only.
- A Host set to stream a non-primary display, live. Unit tests only.
- A Key combo within 3 s of connecting on such a Host. The repeated answer still lists every display, so lumen takes
  the primary as the current one.
- A real Host with physical monitors and a GPU.

## Known limit

With two displays, no list from before the Stream, and the Host set to stream the one that is not its primary, the
only listed display is the primary. lumen cannot tell that from a Host with one display, and says so.

## After the spec review

Fixed: a third quick press on the same repeated answer skipped a display (the test `a_repeated_answer_still_leads_on`
now presses three times, and failed before this fix). The live check passed a third time on this final code
(1 -> 2 -> 1, both displays listed before the Stream), and so did `cargo test --locked --workspace`. The live check
presses once every 20 s, so a repeated answer is checked by the unit test only.
