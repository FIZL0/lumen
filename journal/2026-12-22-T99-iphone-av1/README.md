# T99 journal: stream AV1 on the iPhone 15 Pro

Result: passed. On the iPhone 15 Pro, an AV1 Stream from the Test host's GPU encoder, and the Stats overlay names `AV1 (videotoolbox)`.

Screenshot: [av1-stats.png](av1-stats.png) (a half-size copy: Stats at Full on top of the Stream).

Goal: run `TEST_HOST_ENCODER=vaapi scripts/iphone-check.sh host`, pick AV1 under Settings > Quality > Codec on the phone, and stream. Check that Stats names AV1 with VideoToolbox, that the picture and colours are right in a screenshot, and record the result in `docs/checks.md`.

## What was done

- First run, 2026-12-22: `TEST_HOST_ENCODER=vaapi KEEP_HOST=1 IPHONE_ME=T99 scripts/iphone-check.sh all`. The build went to the Mac and signed fine.
- The Test host bound to the desktop's Tailscale address (the default).
- Second run: `host`, then `phone`, with `TEST_HOST_BIND` set to the desktop's LAN address. This passed:
  - Pairing worked.
  - A default-codec Stream showed a live desktop (the clock moved).
  - Trackpad moves and clicks, and typed text, reached the Host.
- The phone's lock was released after the phone step. Task T70 took the lock right away. T70 also covers the iPhone AV1 run.
- Added `av1.sh` in this folder. It drives the phone one step per call: lock, launch, shot, tap, find a word by OCR, scroll, stats swipe, terminate. It is built on the helpers in `scripts/iphone-check.sh`, like T94's `phone-stats.sh`.
- The Test host this task started was removed so it does not sit idle. The first session gave up its slot with `agent-runner wait-for iphone15` while T70 held the phone.

## The AV1 run (second session)

While this task waited, T70 landed the same AV1 run on main, and lumen's log records it. This task merged main and ran it again, to read the Stats overlay itself, which T70 had not recorded.

Steps:

- Took the phone's lock.
- `scripts/iphone-check.sh build`, `sign`, `host`, and `phone`, with TEST_HOST_ENCODER=vaapi, KEEP_HOST=1 and TEST_HOST_BIND set to the LAN address (passed again).
- With `av1.sh`: launch; tap the gear; tap AV1 in Settings > Quality > Codec (the screenshot showed AV1 selected); Back; tap the Host; three-finger swipe up twice (one line, then Full).

Reading at Full: "60 fps · 4 ms ping · 0 dropped · 7.6 ms decode · ~13 ms latency / 2556x1438 AV1 (videotoolbox) · 35.5 Mbps · 4.1 ms Host / 60 fps received · 0 IDR asked · 0 audio lost / packets 0.0 · queue 0.0 · decode 6.6 · copy 1.0 · redraw 0.0 · upload 2.2 · present 1.0 ms · 0 replaced".

lumen's log: "asking the Host for the video codec=AV1 chroma=4:2:0".

Picture: the xterm with "lumen test host", the xclock and title bars drawn. The desktop background (47, 53, 65), against the Host's #2e3440 = (46, 52, 64), is rounding. The clock's hands changed between two shots 8 s apart.

Then lumen was stopped, the phone's lock was released, and the Test host was removed.

## What failed

- First run, pairing failed over Tailscale. The phone showed the PIN and "Waiting for the computer…". The lumen log showed "connecting to" the Tailscale address on port 57989 and never connected. The Test host saw no pair request ("No pairing request is waiting after 30s", "the test host refused the PIN"). The rig's phone does not reach the desktop over Tailscale. T94 also used the LAN address. Fix: bind to the LAN address (second run).
- Mistake: `av1.sh launch` ran once without holding the lock. The lock step had failed, and the next command did not check it. It launched lumen on the phone through WebDriverAgent at about 00:59, while T70 held the phone. This may have disturbed T70's run.
- Fixed since: every `av1.sh` step but `lock` now refuses to run unless this task holds the phone's lock.
- The helper's first lock guard called `ui-15.sh ME state`, which is no command (`state` takes no name and only says free or busy). It now reads the lock's owner file. Its unlock was also called in the wrong order (`ui-15.sh unlock ME` is right). Both are fixed.

## Not verified

10-bit AV1 (lumen asks for 8-bit); over Tailscale (the rig's phone does not reach the desktop that way); the person's own iPhone; the app as Xcode builds it from the main project (this was the check script's Mac build, ad hoc signed). Nobody looked at the phone's real screen; the screenshots are what iOS drew.

## State afterwards

The phone's lock is released, the Test host is removed, and lumen stays installed on the phone with the removed Test host in its list and AV1 picked in Settings, as after other iPhone checks.
