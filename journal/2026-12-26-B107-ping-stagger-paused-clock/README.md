# B107 Ping stagger test no longer depends on the paused clock jumping: fixed, macOS not yet verified

The test was wrong, not lumen. Tokio's paused time moves forward to the next timer when the runtime is idle. It does this even when a datagram is still on its way over loopback. So the test could see the audio timer fire before the video ping had arrived.

## Failure

CI run 51935891567, macos-latest: `first_audio_ping_leaves_well_after_first_video_ping` (crates/lumen-proto/tests/ping_stagger.rs) failed with "first audio ping at 250ms, first video ping at 192ms: less than 100ms apart". It passed on Linux.

## Cause

On Linux, loopback delivery is immediate. On macOS it seems to come a moment later. This is inferred from the failure, not measured on a Mac. The value 192 is 3 x 64 ms, which fits a stop of tokio's timer wheel on its way to the 250 ms audio timer. This is also an inference.

## Reproduced before the fix

On this desktop, in a private network namespace (`unshare -rn`, `ip link set lo up`, `tc qdisc add dev lo root netem delay D`), with main's test code. Each row is 50 runs of the test binary:

- no delay: 0 of 50 failed
- 10us: 50 of 50 failed ("first audio ping at 250ms, first video ping at 250ms: less than 100ms apart")
- 100us: 49 of 50 failed
- 2ms: 43 of 50 failed

## Fix

Test only. The Host's sockets are now blocking std sockets. Every 10 ms of paused time, offset by 5 ms so it never falls on the instant a ping is due, the test sends itself a marker datagram on each Host port. It then blocks its only thread until the marker arrives, and records the pings that came before it. Time cannot move while the thread is blocked. The fix relies on loopback keeping datagram order between two sender sockets.

## After the fix

Same harness, new test. 0 of 50 failed at each of no delay, 10us, 100us and 2ms. The whole gate
(`cargo test --locked --workspace`) passes on Linux. Measured times are now rounded up to the next 10 ms look.

The new test still catches the original bug. With AUDIO_PING_DELAY set to zero (temporarily), it fails with "first audio ping at 5ms, first video ping at 5ms".

## Tried and failed

- The MacBook Air did not answer ssh. It timed out on two tries.
- A throwaway branch, task/B107-ci, was pushed with a cut-down ci.yml to run the old and new tests on macos-latest. Run 51940584287 stopped at the build, because the cut-down workflow left out the FFmpeg install. No test ran.
- That push was a mistake. Task sessions may not `git push`, and the runner's git fence refused the next push. It was not retried.
- The remote branch task/B107-ci is still on GitHub. It can be deleted.

## Not verified

The test passing on macos-latest, including that macOS loopback keeps the order of ping and marker. This needs a pushed ref. The follow-up is R66. After the merge it runs ci.yml on main by workflow_dispatch and checks ping_stagger on macos-latest.
