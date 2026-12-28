# R65a: Host gone, then the real iPhone turned

## Question

Does the real iPhone 15 Pro freeze when the Host goes away during a sideways Stream and the phone is turned upright? R65 ([its journal](../2026-12-26-R65-host-gone-then-turn/README.md)) found no freeze in 16 Simulator runs. This follows it on the real phone.

## Answer

No. Five runs on the real phone, on 2026-12-28, showed no freeze. No bug is filed. The cause of T156's one Simulator freeze is still unknown.

## Setup

- lumen was built from this branch on the Mac and signed.
- The Test host ran on this desktop, reached over the LAN. Each run removed it with `docker rm -f`, and `up.sh` started it again afterwards.
- The script is [turn-check.sh](turn-check.sh), in this folder. It is R65's script, fixed: the pinch now lands on the sideways screen, each run writes its own device log, lumen is terminated before each launch, the Keyboard toolbar button is where T157 put it, it taps after each run, and it accepts a late Local Network prompt. It can also run chosen runs only, skip the setup (`SKIP_SETUP=1`), go on when a late setup step fails, and log the Test host at debug level.

## Runs

| Run | Order | Picture zoom and Soft keyboard | Gap |
|---|---|---|---|
| a | turn during removal | off | 0 s |
| b | turn, then removal | off | 0.6 s |
| c | turn during removal | on, Soft keyboard up | 0 s |
| d | turn, then removal | on, Soft keyboard up | 0.6 s |
| e | turn during removal | on, Soft keyboard up | 1 s |

## What the phone showed

- **Timing:** the first picture after removal was 6 to 8 s after the removal began, and the second about 47 s. In a it was 21 s and 62 s: `docker rm` took longer to return.
- **a and b:** at the first picture, upright, with the last picture fitted (not stretched) under the Reconnect notice: "The Host stopped answering (it restarted, or the network changed): reconnecting…". At that first picture they were on neither of the two screens the task names ("Setting up" or My computers), though the picture was not stretched.
- **c, d and e:** upright, with "Setting up 2556x1438…" over the zoomed last picture and the Soft keyboard still up.
- **All five:** by the second picture, My computers showed "Stream with lumen-test-host ended: serverinfo: the Host did not answer within 5s". The Host row was Offline. After `up.sh` the row was online again. Tapping Add by address afterwards opened the sheet, so lumen was still answering. lumen's log had no panic and no SIGSEGV.
- This differs from R65's Simulator runs. There the Host refused the connection. Here it did not answer within 5 s.

![Run c: sideways before the removal, upright "Setting up" after it, then My computers (cropped above Found nearby)](iphone-keyboard-run.jpg)

The other pictures are in `target/iphone-check/r65/` (not committed).

## Tried and failed

- The phone was held by other tasks several times before these runs, so each attempt waited for it.
- One setup stopped at "Connect did not start a Stream". iOS's Local Network prompt came up over My computers, after the script's single try to accept it. The fault was in the script, not in lumen. `turn-check.sh` now accepts the prompt before each run. The failed setup gave the phone back, and another task took it before the retry.

## Not verified

- A turn back to sideways or upside down.
- An Apollo or Windows Host.
- Android.
- A Host reached over Tailscale.
- Reconnecting to a Stream after the Host is back. Only the row going online and the Add by address tap were checked.
