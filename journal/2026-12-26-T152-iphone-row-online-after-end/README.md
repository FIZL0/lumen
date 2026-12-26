# T152: B95's check on the iPhone

Result: passed. On the iPhone 15 Pro, the Host's row in the Host list turned online by itself after the person ended a Stream and the Host restarted. No tap on Look again was needed. The check ran in two cases, a restart and a frozen Host, and both passed.

## What was checked

B95's skipped check: end a Stream, restart the Test host at once, and keep the Host list open. The Host's row must turn online with no tap on Look again.

- Date: 2026-12-26. Device: iPhone 15 Pro.
- The app was built on Linux from this branch, so it has B95's fix. The Mac did not answer ssh.
- The Host was the Test host, reached over Tailscale on the default port.
- `end-check.sh` in this folder runs the check. It first runs `iphone-check.sh host` and `iphone-check.sh phone`: install, add, pair and Stream passed. Then it runs the two cases. After End, it only takes screenshots. It never touches the phone.

## Restart case

- End at 02:47:04.
- The Test host was killed and started again by 02:47:06.
- It answered serverinfo at 02:47:08.
- The row was offline until 02:47:12, and online at 02:47:15, about 7 s after the answer.
- Picture: `restart-offline-then-online.jpg`.

## Hang case (like B95's report)

- The Test host was frozen with docker pause just before End was tapped at 02:47:44.
- It was killed at 02:47:55.
- The row was offline at 02:48:01, 02:48:06 and 02:48:11.
- It was started again at 02:48:16 and answered at 02:48:18.
- The row was online at 02:48:20, about 2 s after the answer.
- Picture: `hang-offline-then-online.jpg`.

In both cases the row was still online 8 s later, with no Wake button. The pictures were looked at by eye. They are cropped to the Host's row, because the full ones show the person's own computers. The output of both cases is in `run-output.txt`.

## Other causes ruled out

iOS's own looks after launch do not explain it. They run only while no Host is found on the LAN, and two were found: the full screenshots show them under Found nearby in both cases (not committed, as they are the
person's own computers).

## Changed after the run

The spec review saw that the restart case could pass on a row that never said Offline. `end-check.sh` now fails then.
This run did see Offline in both cases (`run-output.txt`), so its result stands. The script was not run again.

## Earlier tries that failed

The phone was taken by other tasks at each of the first tries (owl-F4, owl-F2, B736a, T114). Each time, the run waited on iphone15.

When the run resumed in another worktree, `target/iphone-check` there held an older signed app, from before the fix. The right one was copied in. After a move, check the app's checksum.

## State after

The phone's lock is released, and the Test host is removed. The phone keeps the lumen build of this check, paired with the removed Test host.

## Not verified

- A real Sunshine hang and core dump. The Test host was frozen and killed instead.
- No control run of the pre-B95 app on the phone. B95 reproduced the fault on the desktop only.
- The iOS Simulator. It was busy, and not needed once the phone passed.
