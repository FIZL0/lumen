# B18: the Stream dies for good after all of lumen is starved of CPU for 6 s

Date: 2026-12-14. Branch `task/B18` (shared with F51).

## Before: reproduced on main's Stream code

Command: `LUMEN_LOG=debug BUSY_TARGET=all scripts/audio-check.sh`. It ran against the Test host (Sunshine image
pinned in scripts/test-host/Dockerfile). This branch already had F51 on it, but F51 changes only decoding. The
control, video and audio paths were still main's.

- lumen's per-second lines: 30 fps for 8 s. Then the starved stretch. Then a burst of 12 decoded frames. Then
  `0.0 fps received` for every second until the end. The rest of the Stream showed no picture and played no sound,
  as the report said.
- `live-check OK: 265 frames decoded in 24.5 s`. lumen did not report the lost Stream. The Audio check failed
  only because the recording was short.
- **The Host ended it.** The Test host's log says `CLIENT DISCONNECTED` at 18:55:37.739, about 6 s into the
  stretch. There was no `Ping Timeout` line. So the Host's ENet timed out the peer: lumen's ENet thread did not
  run, so it acknowledged nothing. ENet's default minimum timeout is 5 s. The Host does not tell the Client.
  It then ignores the Client's packets for the dead peer.
- The burst of frames after the stretch (34 in T47, 12 here) is what the Host sent before it dropped lumen.
  It waited in the video socket's buffer and is read once lumen runs again. After that, nothing comes.
- lumen only notices through its own ENet timeout. That is 10 s after the first unacknowledged ping (as in
  Moonlight). Until then it waits with no picture. When the session finally ended, it ended with "the control
  stream disconnected". live-check ignored that error, because the Stream had already started.

## The fix

- `crates/lumen-proto/src/link_watch.rs` (new): `LinkWatch` watches the ENet thread's own polls. Normally a poll
  comes every 1-2 ms. A gap of 50 ms or more counts as time lumen did not run. The Client sends a reliable ping
  every 100 ms, so a live Host answers within a round trip, and hearing from it clears the count.
  - Lost: lumen did not run for 3 s or more since it last heard from the Host, and the Host then stays silent
    for 2 s while lumen runs.
  - Datagrams read in the poll right after a stall do not count. They may have waited in the socket since before
    the stall.
  - Starving in short slices adds up too.
  - A network outage without a stall is left to ENet's 10 s timeout, as before.
- `crates/lumen-proto/src/control.rs`:
  - The control loop calls the watch on every poll. "The Host was heard" means ENet's `incoming_data_total`
    for the peer went up. ENet resets that count to 0 every second, and the check allows for that.
  - A gap of 1 s or more is logged as a warning.
  - A lost Stream sends the new `ControlEvent::Lost { stalled }` and ends the ENet thread.
- `crates/lumen-app/src/session.rs`: `Lost` ends the Stream with `lost_stream_message`: "the Host dropped the
  Stream: this computer was too busy to answer it for 6.0 s". The app shows it as
  "Stream with <Host> ended: …", the same path every Stream error takes.
- `crates/lumen-app/src/live_check.rs`: a Stream that ended with an error after it started is reported as lost,
  and live-check exits non-zero. Before, it printed OK.
- Examples that match on `ControlEvent` get the new variant (`lumen-proto/examples/*_live.rs`,
  `lumen-app/examples/soft_keyboard_live.rs`).
- Tests: `crates/lumen-proto/tests/link_watch.rs` covers six cases:
  - a 6 s stall with a silent Host is lost, 2 s after the stall;
  - a Host that answers after the stall keeps the Stream;
  - starving in short slices adds up;
  - a 1.5 s stall is left to ENet;
  - a network outage without a stall is left to ENet;
  - 100 ms gaps on a live link for a minute do not add up.

## After: the same check

`LUMEN_LOG=info BUSY_TARGET=all scripts/audio-check.sh` on this branch:

- `WARN lumen_proto::control: the control stream was not served (lumen got no CPU time) seconds=5.99` at
  19:10:23.628.
- The Test host logged `CLIENT DISCONNECTED` at 19:10:22.784, inside the stretch. So the Host really had dropped
  lumen, and this was not a false alarm.
- At 19:10:25.629, 2 s after lumen ran again: `the Host stopped answering after lumen got no CPU time: the Stream is lost`.
- `live-check FAILED: the Stream was lost after 16.5 s: the Host dropped the Stream: this computer was too busy
  to answer it for 6.0 s`. The Audio check exits 1, with lumen's log printed. The brief's check says "or lumen
  reports the lost Stream", and it does.

## No false alarm: the default check

`LUMEN_LOG=info scripts/audio-check.sh` (only the audio threads starved) on this branch: exit 0.
`live-check OK: 903 frames decoded in 30.0 s: 30.0 fps average`. The tone was at 1001.3 / 1001.2 Hz before and
after the stretch, with 0 gaps. lumen did not report a lost Stream.

## Not done: recovering the Stream

The Host has ended the session, so recovering means starting the Stream again (launch or resume), not reviving
it. That is a feature of its own, filed as a follow-up. This task makes the end clear and quick instead.

## Follow-ups filed

- F54: start the Stream again by itself after the Host dropped it.
- B19: after a stall, the per-second stats print absurd rates (for example "36710.7 fps received"), because the
  stats ticker fires its missed ticks all at once.

## Spec review

- Nothing wrong was found, and no path that would end a healthy Stream.
- Kept: the `live_check.rs` change, outside the brief's files. It is how lumen "reports the lost Stream" in the
  brief's check. As a result, any error after a Stream started now fails live-check. Before, live-check printed
  OK over a dead Stream.
- Known: a network outage that overlaps 3 s or more of stalls ends the Stream with the "too busy" message.
  The Host drops the Client after 5 s without acknowledgements in that case too.

## Not verified

- The audio-only case noted on the task (run 4 of T47: video stalled about 6 s, and the sound came back 6.5 s
  late) was not reproduced here. See the default run above. Nothing in this change targets it.
- A Host with a longer ENet timeout: the newer Sunshine in `ref/sunshine` waits up to `ping_timeout`, 10 s. There,
  a 6 s stall does not drop the peer. The Host answers after the stall, and the watch then keeps the Stream
  (unit test `a_host_that_answers_after_the_stall_keeps_the_stream`). This was not run against such a Host.
- Apollo and a real Host on Windows: not run. The rules forbid the windows-vm.
- Starving in slices on a real machine: the cgroup starve here gave one 6 s gap. The sliced case is covered
  only by the unit test.
