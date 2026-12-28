# T161: Wake check with a simulated sleeping computer

On main (695b605) the Wake case failed: the row stayed Offline until Look again. With T161's fix, all 8 checks of `scripts/wake-check.sh` pass. No real computer could be used, so the sleeping computer is simulated.

## Task

Run check F50, which was skipped. Wake a sleeping computer with Wake in the Host list; its row must turn online without Look again. Do the same after a restart during a Stream.

## Why a simulated computer

- The T490 did not answer over ssh (timed out). It was last seen on Tailscale 8 days before.
- work-laptop and steamdeck did not answer either.
- The other two reachable machines must not be put to sleep: one runs other projects' work, and one is a NAS.

## The script

- `scripts/wake-check.sh` runs lumen's real window in the headless session of `scripts/app-user.sh`.
- It makes a virtual Ethernet cable in lumen's network namespace. The far end is the computer's network card, `scripts/wake-check/sleeping_nic.py`, with the saved MAC and no IP address.
- The Test host starts only after the card got the magic packet, plus 20 s.

## Result on main (695b605)

- The magic packet reached the card as a LAN broadcast to 255.255.255.255, port 9.
- The Test host started.
- The row still said "Offline · can be woken" 20 s after the Host answered. The message said "Tap Look again once it has started." The picture is `before-main.png` in this folder.

## Cause

Only the end of a Stream made lumen look again (B45, B95). Wake did not.

## Fix

Small, so done here and not filed:

- `LookAgain::on_wake_sent` in `crates/lumen-app/src/shell/look_again.rs`. It looks every 5 s until the Host answers or is forgotten. There is no limit, as after a Stream.
- The Woke event now carries the Host's uniqueid, because names can be the same.
- The message now always says "It shows as on here once it has started."
- Tests: 2 unit tests in `look_again.rs`, and 1 in `crates/lumen-app/tests/host_look_again.rs`.

## Result after the fix

The full script passed, all 8 checks: Wake, restart during a Stream, and Wake after a lost Stream. The picture is `after.png` in this folder.

## What failed on the way

- Fixed click positions missed, because a message on top moves the rows down. The script now finds them from the heading My computers, with tesseract.
- In the third case the card got no packet. Docker gives the Test host a new MAC at every start. lumen saved the new one at Connect, while the script kept the first. The script now reads `lumen.toml` each time. This is not a lumen bug: lumen's log showed 14 packets sent.
- After an agent-runner update on 2026-12-27, `scripts/app-user.sh start` hung for 5 minutes and failed in a slot. The runner now puts a `docker` of its own first on PATH, and that calls itself for ever when its settings (`AGENT_RUNNER_CONTAINER_*`) are missing. app-user.sh gave its service only PATH; it now passes those settings on too. agent-runner's `docker` should not loop without them, which is for that project to fix.

## Review

The spec review found that a Host forgotten while its Wake was on its way would be looked for without end. `on_woke` now does nothing for a Host that is no longer saved. No test covers this: it needs the window's event loop.

## Not verified

- A real computer (network card, firmware, operating system) that sleeps and wakes, for the reason above.
- Wake from the Host details button. It is the same action, but it was not clicked here.
- macOS, Windows, iOS and Android. The code is the same, but it was not run there.
