# B105 A pairing given up could take the PIN of the next one: fixed

The Fake Host was wrong (crates/lumen-app/src/lab/host.rs, `pair_step`), not the test, and not lumen's own pairing.

## Failure

CI run 51935891567, macos-latest: tests/lab.rs:232 failed with "the Host refused the request: 400 Pairing cancelled".

## Cause

The first pairing request waits for the PIN in a loop, sleeping 20 ms between looks, and knows its own wait only by the Client's `uniqueid`. A cancel clears the wait. When the same Client starts a new pairing before the old request's next look, the old one sees its own `uniqueid` waiting again, carries on, and can take the PIN typed for the new one. The new request then finds nobody waiting and answers "Pairing cancelled". On a slow or late-waking machine the sleep is longer, so the overlap is likelier. That this is why macOS hit it is inferred, not measured.

The task's guess (the cancel reaches the Host after the second pairing started) does not hold. The test starts the second pairing only after the Host has handled the cancel (`!waiting_for_pin()`), and lumen's `await_pending_cancels` waits for it too.

## Reproduced before the fix

With main's code:

- (a) With only the PIN wait's sleep made 50 times longer (1 s) as a temporary change, desktop_layout_pairs_connects_and_streams_fake_hosts failed 4 of 4 at lab.rs:232 with the exact CI message.
- (b) The new test tests/lab_pair_again.rs failed on main's unchanged host.rs in round 0, 5 of 5 runs. The second pairing's reply was status_code 400 "Pairing cancelled".

## Fix

`State.waits` numbers each wait. A request goes on only while its own number is the latest.

## After the fix

- (a) With the same temporary slow sleep, 4 of 4 pass. The temporary change was then removed.
- (b) 5 of 5 pass.

## Tried and failed

- Slowing `POLL` itself. It also paces the accept loops, so the Stream timed out instead.
- A first version of the new test used hosts::pair_host. It passed on the old code, because a debug pairing takes hundreds of ms, longer than the 20 ms window. The test now sends bare /pair requests on connections opened beforehand.

## Files changed

- crates/lumen-app/src/lab/host.rs: the cause is there.
- tests/lab_pair_again.rs: new test.
- tests/lab.rs is unchanged.

## Linux gate

`cargo test --locked --workspace` with the fix: exit 0, both tests above included.

## Not verified

The test on macos-latest in CI. It needs the branch on GitHub, and pushing is the runner's job. The MacBook Air was tried (`ssh mba`: port 22, Connection timed out, asleep). Follow-up task T159 runs it once this is on main.
