# R65: Host gone, then the phone turned

Question: does lumen freeze on an iPhone when the Host goes away during a Stream and the phone is turned right after? T156 saw this once in the Simulator: the picture and the Keyboard toolbar stayed wrongly scaled, the main thread was waiting, and it stayed that way after the Host was back.

## Result

No freeze in 16 completed runs in the Simulator, only 3 of them in T156's own state. 2 further runs crashed (see "Not the freeze"); the second says nothing either way about the freeze. The bug from T156 was not reproduced, its cause is still unknown, and no bug is filed.

## Setup

- Simulator: iPhone 18 Pro, iOS 27.2, its own device (deleted after the runs).
- App built from this branch (main at cf957c9) with `build-ios-linux.sh --simulator`.
- Test host: Sunshine with software H.264, on this machine. Removed with `docker rm -f`, started again with `up.sh`.

## Runs

16 Host removals with a Stream sideways, in both orders:

- turn during the removal;
- turn first, then the removal while lumen sets the Stream up again.

3 of the 16 were in T156's state: zoomed (Picture zoom) with the Soft keyboard up. lumen ran on in all 16.

## Behaviours seen (both as designed)

1. Host gone before lumen's own restart for the new size: the Stream ends within seconds with "the video stream stopped".
2. Host gone while lumen sets the Stream up again after the turn: "Setting up 2622x1476…" stays for 30 s (BACK_WITHIN in `crates/lumen-app/src/host_stop.rs`). `crates/lumen-app/src/launch_or_resume.rs` asks the Host's serverinfo every 250 ms and logs "asking again". After 30 s the app shows the Host list (My computers) with "could not reach the Host: ... Connection refused". During the wait the picture is the last frame, fitted upright, not wrongly scaled. After `up.sh` the Host's row is online again, with no relaunch needed.

## Not the freeze

lumen crashed twice, in the keyboard runs, with SIGSEGV at pc 0x1c0093800, the known Simulator crash (F81a1, which T156 also saw). One crash came during the zoom and keyboard step. The other came with the Soft keyboard up, around the removal and the turn (no "Stream ended" line was logged first). Neither run is in the 16.

## Picture

![Simulator: sideways with Soft keyboard, upright "Setting up", My computers after 30 s, Host back](simulator-keyboard.jpg)

Left to right: sideways with the Soft keyboard before; upright "Setting up"; after 30 s on My computers; Host back.

## Tried and failed

- `x86sim key` takes one key at a time.
- lumen's info lines were not in the Simulator's os_log. `x86sim launch --console --env LUMEN_LOG=debug` captured them.
- After `key` typing the Soft keyboard did not come up until `keyboard hardware disconnect`.
- Scripted taps at fixed places moved when a message banner changed height. In three runs in a row the tap hit Pair on a person's own computer found nearby. The pairing screen showed, no PIN was entered anywhere, and it was cancelled. Nothing was paired.
- Restarting lumen before each run fixed the taps.

## Real iPhone 15 Pro

Not run: the phone was held by other tasks each time it was looked at. Filed as R65a. lumen's IPA built and signed here. `iphone-turn-check.sh` in this folder is written for that run and has never been run.

## Not verified

- Apollo or Windows Host.
- Android.
- A Host that goes silent (cable pulled) instead of refusing the connection.
- The real iPhone (see above).
