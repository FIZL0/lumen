# T94: which stage is large on the iPhone (2026-12-21)

In progress: not measured yet. The iPhone 15 Pro was locked by task B72.

Task: the check B38a left by hand. Open a Stream on the iPhone 15 Pro, step the stats to Full, read the last line
(packets to present, and replaced), and say which number is large.

## Done so far

- Built (on Linux, the Mac did not answer) and signed main's lumen at e0fab96: `target/iphone-check/Lumen-signed.ipa`.
- Wrote `phone-stats.sh`, not run yet. It steps the stats to Full with the three-finger swipe up, takes screenshots,
  and reads every frame's times from lumen's log.

## Next

1. Take the phone's lock as T94, and check whether main has moved (B72 changes how frames are shown); rebuild if so.
2. Start a Test host of this task's own: `TEST_HOST_NAME=lumen-test-host-t94 TEST_HOST_PORT=55989
   TEST_HOST_ENCODER=vaapi TEST_HOST_BIND=<LAN address> scripts/iphone-check.sh host`.
3. With the same name and port, `IPHONE_ME=T94 phone-stats.sh install`, then `run`.

## Not verified

- Everything on the phone, until the steps above have run.
