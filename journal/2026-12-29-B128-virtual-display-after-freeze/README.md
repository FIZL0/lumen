# B128: the Virtual display after a Host freeze

Result: fixed. On main (3654469a) the check failed: after freezes of 25 s, 12 s and 6 s, the Stream came back on the Host's physical display (1280x800, black bars), not the Virtual display. With the fix the same check passes: after freezes of 25 s, 6 s and 5 s the Stream came back on a new 1920x1080 Virtual display, started 0.4 to 0.6 s after the Host went on.

Date: 2026-12-29
Branch: task/B128

## Task

After an Apollo Host was frozen, the Stream came back on the Host's physical display (1280x800, black bars), not the Virtual display.

## Setup

- Host: Apollo 0.4.6, the Apollo test host, set up with scripts/apollo-host/up.sh and T58's `apollo.sh setup`.
- Desktop: release build of main (3654469a), `LUMEN_LOG=debug scripts/app-user.sh start apollo`, app Desktop, 1920x1080.
- freeze-check.sh in this folder (uses T58's apollo.sh and freeze.ps1): `freeze-check.sh NAME SECONDS`. Pictures and logs go to target/b128/NAME-*.

## Before the fix

The check fails on main, for freezes of 25 s, 12 s and 6 s each. Windows listed DISPLAY1 1280x800 and DISPLAY2 1920x1080 before the freeze, and only DISPLAY1 1280x800 after. lumen sent /resume, and Apollo's log says Capture size 1280x800.

before-main-fixed.jpg, left to right: before the freeze, after it on main (25 s), after it with the fix (25 s).

## What Apollo shows

- serverinfo gives no hint: VirtualDisplayDriverReady stays true and currentgame stays set after the freeze.
- While frozen, a TCP connection to the Host's HTTPS port opens in under 1 ms, but no answer (not even TLS) comes.
- The encoded picture keeps the size asked for (the Host adds the bars), so comparing the picture's size with the size asked for cannot work. Reading the black bars (black_bars.rs) takes about 2 s of pictures, is fooled by a desktop dark at its edges, and shows nothing when the physical display has the window's shape.

## Fix

New module crates/lumen-app/src/frozen_host.rs. When a Stream is started again with the Reconnect notice (the Host stopped answering, not this computer being too busy), lumen opens a bare connection beside each serverinfo request. A connection that opens within 1 s while the answer takes 0.5 s or more (and at least 8 times what the connection took, for slow links) means the Host was frozen. Then, when SizeChange::choose says Relaunch (Apollo, Virtual display on, Desktop or Apollo's built-in Virtual Display app is the app asked for and the one that runs), lumen sends /cancel then /launch, as a resize does. If /cancel is refused, it resumes. Any other app is resumed and stays open, since /cancel could lose unsaved work: it still comes back on the physical display.

## Checks after the fix

Same check, same freezes:

- 25 s and 6 s freezes: /cancel, then /launch. Windows lists DISPLAY2 1920x1080 again, and Apollo captures 1920x1080.
- The Stream started 0.4 to 0.6 s after the Host went on.
- Those two runs had a limit of 1.5 s for the answer. The spec review pointed out that freezes of about 4 to 5.5 s would
  still get /resume, so the limit is now 0.5 s. With it, a 5 s freeze: /cancel, /launch, DISPLAY2 1920x1080 is back.
- A 3 s freeze: the Stream goes on without a reconnect, but Windows loses the Virtual display. This is another path (no
  Stream ends, so nothing asks), filed as B143.

## Controls

- Network outage of 10 s (iptables DROP in the windows-vm container's FORWARD chain, removed after): /resume only, no /cancel, Virtual display kept.
- Whole VM paused 20 s (docker pause): Windows still listed the Virtual display afterwards, so that kind of freeze does not lose it. The Stream itself ended there, with the reason shown, because it was the fourth drop within 120 s (MAX_RESTARTS is 3), caused by the checks running back to back; so the reconnect after a pause was not seen.

## Offline tests

crates/lumen-app/tests/frozen_host.rs (6 tests, mock Host) and one unit test in frozen_host.rs. All passed, with stream_restart and stop_app.

## Why B119's check missed it

The task's note says "still broken after B119", but B119 fixed another bug: the swapped sides of a tall window with Apollo's Virtual Display app and the setting off. Its check never froze the Host, so it could not show this one, and B119 never claimed to fix it.

## Put back

T58's apollo.sh teardown run, lumen-app-user unpaired, windows-vm stopped (it was stopped before).

## Not verified

- A freeze of 4 to 4.5 s: lumen notices the silence after 4 s, so less than the 0.5 s limit is left (B143 has it).
- The 25 s and 6 s freezes and the network outage live with the 0.5 s limit: they ran with 1.5 s. In an outage no
  connection opens, whatever the limit.
- A real hang of Apollo rather than a suspended process.
- A reconnect after the whole machine paused or slept.
- An app other than Desktop on real Apollo (offline test only).
- Slow links (unit test only).
- Windows, macOS, iOS and Android Clients (the code is shared, with no cfg, and these were not run).
