# T94: which stage is large on the iPhone (2026-12-21)

Result: decode is the largest stage, about 6.8 ms. No stage's median is above 7 ms, less than half a frame at 60 fps; single frames took longer (up to 21 ms in one stage). The Stream was not laggy during the run (60 fps, 0 dropped), so the "while it feels laggy" condition did not occur. These are a healthy Stream's numbers.

The longer wait is not on the Stage line. From present to the screen it is about 32 ms. The Stage line adds up to much less than that.

Task: the check B38a left by hand. On the iPhone 15 Pro, open a Stream while it feels laggy, step the Stats overlay to Full, read the last line, and say which number is large.

## Numbers

At the start of the run, the Stage line (Full) read: packets 2.0, queue 0.1, decode 6.7, copy 0.9, redraw 0.0, upload 2.3, present 0.9 ms, 0 replaced.

About 50 s later it read: packets 2.0, queue 0.1, decode 6.8, copy 1.0, redraw 0.0, upload 2.1, present 0.8 ms, 2 replaced. The replaced count is for that last second. This is the reading in [full-stats.jpg](full-stats.jpg).

Whole run, one run of about 60 s, from lumen's log. Median / p95 / max, in ms:

| Stage   | Median | p95  | Max   |
|---------|--------|------|-------|
| packets | 1.99   | 3.28 | 9.26  |
| queue   | 0.08   | 0.12 | 19.01 |
| decode  | 6.88   | 7.23 | 16.03 |
| copy    | 0.96   | 1.18 | 4.23  |
| redraw  | 0.05   | 0.07 | 20.76 |
| upload  | 2.28   | 2.70 | 3.88  |
| present | 1.25   | 3.98 | 11.53 |
| total   | 13.76  | 16.29 | 33.49 |

3519 frames shown, 47 replaced (1.3 %). The first 60 shown frames are left out of the times.

## The longer wait

This is not on the overlay. These come from Metal's presentedTime ("frame on screen" log lines), in ms, median / p95 / max:

- present to screen: 32.37 / 33.03 / 41.17
- first packet to screen: 45.93 / 48.70 / 65.06
- frames dropped by the screen: 0

That is over twice all the overlay's stages together. B41 found and worked on this wait. Its after-run had a 27.06 ms wait, 39.19 ms to the screen, and a total of 12.32. B41 used a 2556x1178 picture and this run used 2556x1438. Each was one run at a different picture size, so the difference is not shown to be a regression.

Before B38b's fix, present was 28.99 ms (median) with 1781 replaced in 60 s (journal/2026-12-21-B38b-stream-lag). That was the large number when the lag was reported.

## Setup

- main at d1d8124, merged (it includes B41 and B72). Built on Linux, because the Mac did not answer. Signed.
- The iPhone 15 Pro, over Wi-Fi, to a Test host of this task's own on this desktop's LAN address.
- TEST_HOST_ENCODER=vaapi, HEVC, 2556x1438 at 60 fps, 35.5 Mbps. A busy random-text terminal ran on the Test host.
- The stats were stepped to Full with the three-finger swipe up, sent through WebDriverAgent.

## How to repeat

1. Hold the phone's lock: `ui-15.sh lock ID`.
2. `scripts/iphone-check.sh build`, then `sign`, then `host` with TEST_HOST_NAME, TEST_HOST_PORT, TEST_HOST_ENCODER=vaapi and TEST_HOST_BIND=<LAN address>.
3. With the same name and port, and IPHONE_ME=ID: `phone-stats.sh install`, then `phone-stats.sh run 50`.

## On the way

The phone was locked by B72 at first. So the slot was given up, and the build was made again after main moved.

## State afterwards

The phone's lock is released and the Test host is removed. lumen stays installed, with the removed Test host still in its list, as after every iPhone check.

## Not verified

- The numbers while a Stream feels laggy. None did here.
- Over Tailscale or a slow link (B72's case).
- The person's own iPhone.
- A moving finger during the run (B41 measured that).
- The app as Xcode builds it.
