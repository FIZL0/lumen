# T177: turning a phone keeps the app open on an Apollo Host

Result: not run yet. Waiting for the iPhone 15 Pro (state at 2026-12-28 02:54).

## Purpose

B110 checked the resize path on the desktop. T177 runs the same check by hand on a real phone: turn the phone while a Stream shows an app other than Desktop from the Apollo test host.

Expected: the app stays open (same process id and start time), the picture gets black bars, and the line "To get the new shape, close NAME and open it again." shows.

## Done so far

- `IPHONE_ME=T177 scripts/iphone-check.sh build` and `sign` both succeeded. The signed app is `target/iphone-check/Lumen-signed.ipa` in this worktree (git-ignored).
- The iPhone 15 Pro is the only phone attached. adb lists no Android phone.
- The phone's lock is held by another project's task, owl-T11. It was in active use at two looks about a minute or more apart, so the phone was not touched.
- The Apollo test host was not started. windows-vm is stopped, as it was found.

Second try, 03:49:

- The runner said the phone was free, but another project's task (F615a) took its lock first, and still had it at 03:51.
- `up.sh` with the LAN address worked: windows-vm was recreated and serverinfo answered on 127.0.0.1. `down.sh` stopped it again. The stopped container still has the LAN ports published, until an `up.sh` without `APOLLO_HOST_BIND`.
- `target/iphone-check/Lumen-signed.ipa` had been replaced at 03:43, not by this task (probably B120, in this worktree's shared `target/`). This branch's app was built again and kept as `target/iphone-check/t177/Lumen-signed-T177.ipa` (sha256 starts 7a6bba9b). Install that one.
- Next time take the phone's lock first, and start Apollo only once it is held.

Third try, 05:17 (worktree s1 now): another project's task (owl-F26c) had the phone's lock already, and still had it after a minute of tries.
The kept app is in `/home/ryha/runs/lumen/s2/target/iphone-check/t177/`. windows-vm was running, up 7 minutes, not started by
this task, still with the LAN ports: someone else may be using it, so it was left alone. Look who uses it before `down.sh`.

Fourth try, 05:18 (worktree s2): owl-T9a had the lock before this session's first command, and kept it through a minute of
tries every half second. `wait-for` does not reserve the phone, so with other projects also queueing for it, each resume is a race.

## Plan (steps 1 and 3 to 6 untried)

1. Take the phone's lock: `phone_lock` from the sourced `scripts/iphone-check.sh`, with `IPHONE_ME=T177`.
2. Start Apollo with the LAN address: `APOLLO_HOST_BIND="127.0.0.1 <desktop LAN address>" scripts/apollo-host/up.sh`. This recreates the container so the ports are published there. The phone is not on the tailnet (T115), and the firewall blocks these ports on Tailscale, so the LAN address is used. A Stream over the LAN address was never tried (T129), so whether video arrives is part of what this check finds out.
3. Add a Notepad app through Apollo's web API, as B110 did.
4. Install lumen, pair with `scripts/apollo-host/pin.sh`, pick Notepad in Host details' App row, then Connect.
5. Turn the phone with WebDriverAgent's orientation call, LANDSCAPE then PORTRAIT, as T115 did. Read Notepad's process id and start time over ssh before and after, and take screenshots.
6. Put things back: delete the Notepad app, unpair the Client, run `up.sh` without the LAN address so the ports are published as before, run `down.sh`, and give back the phone's lock.

## Not verified

- The whole check. The phone is in use, so nothing above has run.
- A turn by a real hand. The plan turns the phone with WebDriverAgent's orientation call, not by hand.
