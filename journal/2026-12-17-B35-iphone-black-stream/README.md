# B35: the iPhone showed a black Stream, and the Host's monitor went black

Date: 2026-12-17. Branch `task/B35`.

On the iPhone, a Stream to this desktop showed only black, and the desktop's monitor went black too. The cause is in the person's own prep script for the Host, not in lumen. lumen's side was checked and draws the first frames. No lumen code changed.

## The report

- The person, 2026-12-17 14:38: "i connected and the screen went black on both devices". The iPhone build was the one of 14:36, sent by Taildrop.
- The Host was Sunshine on this desktop (Hyprland, capture wlr). The app was "Desktop", whose prep command is the person's own script `~/bin/stream-display` (outside the repo).
- That script's `start` makes a headless output STREAM sized to the Client, and turns the desktop's monitor (DP-1) off.
- It also leaves a watcher. On the log line "CLIENT CONNECTED" the watcher runs the same stream_on again (make STREAM, turn DP-1 off). On "CLIENT DISCONNECTED" it turns DP-1 back on.

## Reproduced (before): the Host's own log of that session

Sunshine's log (`~/.config/sunshine/sunshine.log`), 2026-12-17:

```
14:38:05.453 New streaming session started [active sessions: 1]
14:38:05.474 CLIENT CONNECTED
14:38:05.476 [wlgrab] Monitor 0 is DP-1
14:38:05.477 [wlgrab] Selected monitor [... (DP-1)] for streaming
14:38:05.477 Creating encoder [hevc_vaapi]
14:38:05.602 [wayland] Delete: 79        <- DP-1's output goes away (the watcher turned it off)
14:38:17.739 CLIENT DISCONNECTED
14:38:18.190 Executing Undo Cmd: [~/bin/stream-display stop]
```

- There is no "Executing Do Cmd" before the session. The Desktop app was still running from a session of 2026-12-16 05:43. That one streamed STREAM at 2622x1206 and ended with CLIENT DISCONNECTED, which removed STREAM.
- So lumen resumed the app, as Moonlight does. The prep command did not run. Sunshine picked the only output there was (DP-1), 3 ms after CLIENT CONNECTED. 125 ms later the watcher turned DP-1 off.
- Sunshine kept capturing the output that was gone. It never picked a display again (no reinit in the log). The Client got only black, and the Host's monitor was off: black on both.
- The monitor came back when the Client disconnected.
- A control session on 2026-12-17 read the same log and reached the same cause. The person was asked whether to change the script. No answer yet.

## lumen draws the first frames (after-style check of lumen's side)

- `scripts/desktop-check.sh` against lumen's own Test host (headless sway), 2026-12-17 22:51. The first Stream's screenshot at 4 s shows the Test host's desktop (terminal, xclock), not black: [desktop-check-first-stream-4s.png](desktop-check-first-stream-4s.png).
- All first-Stream, second-Stream and X11 lines passed. One line failed: "Xvfb: the moves add up to 40 right and 30 up, as sent (got 80, -60)". That is the known bug B34 (X11 doubles relative mouse moves), not this one.
- So the black Stream is not lumen failing to draw. Sunshine sent black frames of a monitor that was off.

## Tried and failed

- `scripts/iphone-check.sh all`: the Mac timed out (offline, last seen 8 min before). So there was no new iOS build.
- With the 14:36 IPA (the one the person got):
  - `sign` passed.
  - `host` started the Test host, but failed its reach check because the Mac could not be reached.
  - `phone` stopped at "WebDriverAgent didn't answer ... (re-sign it?)". The rig's WebDriverAgent is unsigned again (as in T73 and T82), so the phone could not be driven.
- Not done on purpose: connecting lumen to the real Sunshine on this desktop. Its prep script would turn the person's monitor off.

## What fixes it

The fix is in the person's script `~/bin/stream-display`, outside lumen. Options put to the person:

- Recommended: drop the watcher's reaction to "CLIENT CONNECTED". A resumed session then streams the monitor as it is (16:9), and the monitor stays on. A fresh launch still gets the Client-sized display.
- Or keep the script, and quit the Desktop app in Sunshine's web page before connecting.

## Not verified

- The Stream on the iPhone itself: the rig's WebDriverAgent is unsigned, and the Mac was offline.
- That the script change fixes the person's case. It waits on the person's choice, and testing it would turn the person's monitor off.
