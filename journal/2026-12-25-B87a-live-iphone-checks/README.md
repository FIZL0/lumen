# B87a: the live iPhone checks left from B87 (2026-12-25)

Result: passed. On the iPhone 15 Pro, a Stream came back after Home and after 1 s and 10 s away. `scripts/iphone-check.sh all` passed three times in a row, and B87's back check passed. Nothing in lumen or in `scripts/iphone-check.sh` needed a change.

Build: this branch. Its app code is main's at 2eaab09. Built on Linux, because the Mac did not answer. The phone reached the Test host over the LAN, not Tailscale. All times are 2026-12-25, local time.

## Timeline

The output of the three runs and the back check is in `three-runs-output.txt`.

- 19:45: a single `scripts/iphone-check.sh all` passed (IPHONE_ME=B87a, KEEP_HOST=1, over the LAN), in 2 minutes.
- 19:49: the next run stopped before it touched the phone: "iPhone 15 UI is locked by R150". Each run gives the phone back at its end, and another task took it while this run was building. The lock worked as meant.
- So `three-runs.sh` in this folder holds the phone across the three runs and the back check. Between runs, its `unlock` only tidies the phone (closes apps, screen off). It really unlocks at the end.
- 20:10: `three-runs.sh` stopped at the Test host start of run 1: "UDP port 57999 is already in use on this machine". A moment later nothing held the port. What held it was not found. Likely some program's short-lived outgoing socket (inference, not proven).
- 20:11:00 to 20:18:06: three runs in a row, all exit 0 (20:12:53, 20:16:09, 20:18:06). In each, the Host decoded the typed string, 68 or 69 pointer moves and 2 button events. No run lost the phone's lock.
- 20:18:06 to 20:19:01: B87's `back-check.sh` ran for the first time, unchanged, and passed.
  - Away 1 s: the shots were 1.7 s and 3.7 s after the launch. The picture was 0.0 off the Stream before, and the xclock's hand moved between the two shots.
  - Away 10 s: the shots were 1.9 s and 3.7 s after the launch. 0.0 off, and the hand moved. (The limit was 5 s.)
  - `lumen.log` after the 10 s run: 20:18:44.25 "back from another app: starting the Stream again", then 20:18:45.29 "the Stream started". That is about 1 s. After 1 s away there is no such line. The Stream just went on, as background.rs intends (under 3 s).
- Screenshots in this folder, looked at by eye: `back-1-before.jpg`, `back-1-away.jpg` (iOS Home Screen), `back-1-1.jpg`, `back-1-2.jpg`, and the same four for `back-10-`.

## Reproduced

The bug this task was to fix, if it existed (the Stream does not come back moving), did NOT reproduce on main's app code. So nothing was changed in `shell/stream.rs` or `background.rs`.

B87's own bug (the lock given away) was reproduced in B87's journal, before its fix.

## Not verified

- The lock fix under its original trigger. No iFizBox session was seen to end in the same slot number while these runs held the phone. B87 reproduced that offline with the real iFizBox scripts.
- The script's own taking and giving back of the lock, more than once. Only the 19:45 run did both by itself. In the
  three runs in a row, `three-runs.sh` already held the lock, and gave it back at the end.
- Tailscale. The runs used the LAN only.
- The phone locked with the side button rather than Home.
- Away times other than 1 s and 10 s. B71 checked 10 s and 2 min on 2026-12-21.
- A person's own finger swiping Home. Home was sent by WebDriverAgent.
