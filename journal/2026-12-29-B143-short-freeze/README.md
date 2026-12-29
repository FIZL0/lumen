# B143: a running Stream launches Desktop again after a short freeze

Result: fixed. On main (b0295882) the check fails: after freezes of 3 s and 4.2 s Windows lists only DISPLAY1 1280x800, and the Stream shows black bars in lumen. With the fix the same check passes: DISPLAY2 1920x1080 is listed again and the picture fills the window.

Date: 2026-12-29
Branch: task/B143

## Task

After a short freeze of an Apollo Host (about 3 s), the Stream went on, but the Host's Virtual display was lost. Windows showed only the physical display, 1280x800, with black bars.

## Setup

- Host: Apollo 0.4.6, the Apollo test host, set up with T58's `apollo.sh setup`.
- Desktop: release build of main (b0295882), `LUMEN_LOG=debug scripts/app-user.sh start apollo`, app Desktop, 1920x1080.
- check.sh in this folder: `check.sh freeze|cut MS [NAME]`. A freeze uses freeze-ms.ps1, which takes milliseconds (T58's freeze.ps1 takes whole seconds only). A cut drops all packets in the windows-vm container's FORWARD chain.

## Before the fix

On main, the Virtual display was lost after these freezes:

- 2 s (B128's freeze-check.sh, 2 s)
- 3 s
- 4.2 s
- 1.8 s
- one of two freezes of about 1.6 s

It was kept after freezes of 1.0 s (twice) and 1.3 s. So the limit is shorter than the task said. The task said the Host was silent for 2 s or more, but the loss starts before that.

After 4.2 s the Stream was lost at 4 s and came back with /resume. After 2 s and 3 s the log had no line at all: the Stream just went on. Between runs the window was resized to half and then to full, which makes a new Virtual display.

main-3-main-4-fixed-3-fixed-4.jpg, left to right: after 3 s on main, after 4.2 s on main, after 3 s with the fix, after 4.2 s with the fix.

## Fix

Changes in crates/lumen-app/src/frozen_host.rs (FreezeWatch) and session.rs.

Only for a Stream where a relaunch closes nothing. SizeChange::choose says Relaunch for this: Apollo, Virtual display on, and Desktop or Apollo's Virtual Display app. The session checks the control stream every 100 ms. When acknowledgements are missing for 1 s (ControlStats' last_gap, that is LinkStats::last_gap), it opens a connection to the Host's HTTPS port and asks for serverinfo. If no answer comes within 0.5 s (or 8 times what the connection took), it opens a second connection.

- Both connections open and no answer: the Host is frozen.
- No connection opens: network. lumen tries again while the gap lasts.

When the Host goes on after a freeze, the Stream is taken down with /cancel and set up again with /launch, inside the same session, as a resize does. The person sees the picture stand still a little longer. There is no Reconnect notice and no use of the 3 restarts.

When the Stream is lost first (4 s and more), the freeze is remembered (Connected::froze_before). The Stream started in its place then launches again, even when the Host answers at once by then. That covers freezes of 4 to 4.5 s.

Any other app stays open, as in B128, and still shows the physical display.

Choice: a freeze of about 1.5 to 2 s sometimes keeps the Virtual display, and lumen cannot tell, because serverinfo says nothing. So it relaunches Desktop then too. That is a short pause for nothing, rather than black bars.

## Checks after the fix

Freezes of 3.0, 4.2, 1.6, 1.8 and 2.0 s: each time the log says "it is frozen", lumen relaunches, and Windows lists DISPLAY2 1920x1080. The Stream started again 0.4 to 0.9 s after the Host went on.

A freeze of 1.0 s: nothing is done, and the Virtual display is kept.

## Controls

Network cuts, using check.sh cut:

- 2 s and 3 s: no /cancel, no restart, Virtual display kept. In the 3 s cut the log shows the connection opening right after the cut ended, and serverinfo asked and answered. So it was not taken for a freeze.
- 4.5 s: the Stream was lost at 4 s and came back without a relaunch. Virtual display kept.

## Offline tests

crates/lumen-app/tests/frozen_host.rs has 4 new tests, 10 in all. The mock Host can now freeze.

- a_running_stream_launches_desktop_again_after_a_short_freeze
- a_running_stream_of_another_app_goes_on_after_a_short_freeze
- a_freeze_that_ends_as_the_stream_is_lost_is_remembered
- a_host_that_first_keeps_the_app_after_a_short_freeze_is_asked_again (added after the spec review, not run on main)

Run against main's code (only the new field left out of the mock), the first and third FAILED. There was no second Started event, and /resume was sent in place of /cancel and /launch. The other 7 passed. With the fix, all 10 pass. There is also one new unit test in frozen_host.rs.

## Spec review

It found that a Host which refuses /cancel after the freeze would be resumed on its physical display with no warning. Now the next run asks once more, and warns when that is refused too. This was added after the live runs, and is checked offline only.

## Why B119's check missed it

B119 was another bug: the swapped sides of a tall window with Apollo's Virtual Display app and the setting off. Its check never froze the Host, so it could not show this one. B128's check also froze for 3 s, saw this, and filed it as this task.

## Put back

lumen-app-user unpaired, T58's teardown run, windows-vm stopped. The iptables rules were removed after each cut.

## Not verified

- A real hang of Apollo rather than a suspended process.
- Freezes of about 1.3 to 1.6 s are at the edge. A freeze shorter than about 1.5 s that still loses the Virtual display would not be noticed.
- Slow or lossy links, and Tailscale (unit test and reasoning only). On a link where a connection takes 200 ms to open, lumen knows of a freeze only after about 3 s, so it misses one of 2 to 3 s.
- A Wi-Fi roam.
- An app other than Desktop on real Apollo (offline test only).
- Windows, macOS, iOS and Android Clients: the code is shared with no cfg, and these were not run.
