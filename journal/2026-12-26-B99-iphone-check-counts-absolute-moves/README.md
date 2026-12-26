# B99 iphone-check counts absolute moves: fixed

## Result

Fixed. The Trackpad step of scripts/iphone-check.sh now counts relative and absolute mouse move packets.

## Bug

Since B98, Trackpad mode sends an absolute position with every move. The script's sed filter and its moves= count
looked only for "relative mouse move packet". So on a working drag it would say "the Host saw no pointer move from
the trackpad".

## Fix

In scripts/iphone-check.sh:

- host_input SINCE is the filter. It now includes absolute mouse moves.
- pointer_moves counts both kinds, relative and absolute.
- Moves are counted from just before the drag, not from pairing. Since B98, lumen also sends one absolute position by
  itself when the Stream shows (TouchTrackpad::place_pointer). Counted from pairing, the check would pass even if the
  drag did nothing.
- target/iphone-check/host-input.log still covers everything since pairing.
- Clicks and text are counted as before.

## Check

Own Test host in container lumen-test-host-b99 (port 29989, debug log). scripts/test-host/input-live.sh was run twice.
Each run sends 1 absolute and 1 relative move. The script was sourced and its own helpers were used.

- Before the fix, main's filter and count failed on that log with the relative packets taken out, as Trackpad mode
  leaves it (2 absolute packets in it): 0 moves. This is the bug.
- After the fix, same log: 2 moves.
- On the full log: 4 since the start, 0 when counted from after the first run, 2 after the second run.
- bash -n passes.

The packets came from the input_live example, not from a swipe in Trackpad mode.

## Not verified

- The whole scripts/iphone-check.sh on the iPhone 15 Pro. The phone's lock was held by other sessions (owl-F5
  at the start, F614 at the end). The task allows the saved-log check then. T157 (iPhone 15 Pro runs) waits on this task.
- The Mac did not answer ssh either (timed out).

## Left in place

Nothing. The Test host container lumen-test-host-b99 was removed.
