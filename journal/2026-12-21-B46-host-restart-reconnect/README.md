# B46: a Host restart reconnects the Stream

## What was reported

Finding X2 in docs/research/app-use-verdicts.md. A Host restart by SIGTERM ends the Stream at once with "the Host ended the Stream: Graceful". lumen does not reconnect.

"Still broken after B20" in the task line does not apply here. B20 is the Android video decoder, and its check never restarts a Host.

## Why it happens

The Host side is in Sunshine and Apollo, src/stream.cpp, in the control broadcast loop. The loop ends on shutdown (SIGTERM), or when the app is no longer running. Both cases send the same termination code 0x80030023 (graceful). So the message cannot tell a stopping Host from an app ended on the Host.

What differs is that on shutdown nvhttp stops the web servers at the same moment. After an app end they keep answering.

A second form was found live. Sunshine sometimes disconnects the Control stream without sending the message at all ("the control stream disconnected"). The cause is the same, and lumen also ended there.

## Reproduced before the fix

Run on main with lumen's live check against the Test host (own container, port 60589). `docker restart` (SIGTERM, down about 2 s) during the Stream made main print "live-check FAILED: the Stream was lost after 4.3 s: the Host ended the Stream: Graceful".

Closing the app through the web UI (POST /api/apps/close) gave the identical message.

In the real window (private headless sway), main went to the Host list with that message, and the row showed Offline. The picture is before-main.png, cropped to the message bar because the list shows other computers.

## Fix

- New file crates/lumen-app/src/host_stop.rs. After the Host closes the Stream, it asks serverinfo every 100 ms.
  - Two failed answers in a row mean the Host stopped. SessionEvent::HostStopped shows the Reconnect notice. When it answers twice in a row again, SessionEvent::Dropped fires, so the existing StreamRestarts path starts the Stream again. That is 3 times in 2 minutes at most, so no loop.
  - Still answering after 1 s means the app was ended. The Stream ends with the old reason.
  - Not back within 30 s: the Stream ends with "the Host stopped and did not come back".
  - If the person ends the Stream during the wait, it ends at once with no reconnect.
- session.rs: a failed input send no longer ends the Stream by itself. The Control stream's last event, read next, gives the reason.

## Checks after the fix

- Restart: 5 of 5 runs came back by themselves (4 live-check runs, 1 real window), about 1.3 to 2.6 s after the goodbye, at 60 fps afterwards. The picture during the wait and after is after-fix.png.
- Host down 6 s or more: came back once the Host answered (about 9 s).
- App closed on the Host: ended after about 1.5 s, no reconnect.
- Host stopped for good: ended after 30 s with the new message.
- `cargo test -p lumen-app --test host_restart_reason`: 11 pass, 7 of them new.

## Limits and choices

- An app ended on the Host now shows the frozen picture about 1 to 1.5 s longer.
- A restart that starts a fresh Host program means the app is launched anew.
- Resizing the window while the Host is away sets the Stream up again at once. That fails if the Host is still down, as already happens for a dropped Stream.
- The unit tests cover the decision (host_stop, StreamRestarts), not the few lines in session.rs `run` that call it: that needs a whole mock Host with TLS, RTSP and video. The live checks above cover those lines.
- When the app is ended on the Host and the network also fails for two questions in a row in that same second, lumen takes it for a restart and starts the app again.
- Quitting during the wait also asks the Host to end the app, once and for 1 s at most (added after the spec review; not tried live).

## Not verified

- Apollo live. Only its source was read: same code 0x80030023, and web servers stop on shutdown. This includes a Windows service restart.
- Phones.
- A real systemd restart. `docker restart` sends the same SIGTERM.
- A Host whose web port vanishes behind a firewall or a power-off. Only the timed test covered this.
