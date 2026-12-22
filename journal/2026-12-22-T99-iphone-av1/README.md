# T99 journal: stream AV1 on the iPhone 15 Pro

In progress: waiting for the iPhone.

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
- The Test host this task started was removed so it does not sit idle. The slot is given up with `agent-runner wait-for iphone15`.

## What failed

- First run, pairing failed over Tailscale. The phone showed the PIN and "Waiting for the computer…". The lumen log showed "connecting to" the Tailscale address on port 57989 and never connected. The Test host saw no pair request ("No pairing request is waiting after 30s", "the test host refused the PIN"). The rig's phone does not reach the desktop over Tailscale. T94 also used the LAN address. Fix: bind to the LAN address (second run).
- Mistake: `av1.sh launch` ran once without holding the lock. The lock step had failed, and the next command did not check it. It launched lumen on the phone through WebDriverAgent at about 00:59, while T70 held the phone. This may have disturbed T70's run.
- Fixed since: every `av1.sh` step but `lock` now refuses to run unless this task holds the phone's lock.

## Not verified

- The AV1 Stream itself. Not run yet, because T70 holds the phone.
- Stats naming AV1 with VideoToolbox. Not run yet.
- Picture and colours in a screenshot. Not run yet.
- The `docs/checks.md` entry. Not written yet.
