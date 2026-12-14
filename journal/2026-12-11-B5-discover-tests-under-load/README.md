# B5 lumen-proto tests/discover.rs fails under load

Task B5 was to make `crates/lumen-proto/tests/discover.rs` pass on a busy machine.

## Cause

The tests gave localhost fake Hosts 300-500 ms probe timeouts and asserted wall-clock bounds (discovery < 3 s; silent probe >= 250 ms and < 2 s). On a busy machine a responder misses the 500 ms timeout and is dropped.

## Reproduced on main

Before the fix, the test binary ran 20 times pinned to CPU 0 (`taskset`) with 60 busy shell loops pinned to the same CPU: 5 of 20 runs failed.

- `tailscale_peer_found_only_by_tailscale` found 0 hosts instead of 1.
- `discover_merges_by_unique_id_and_drops_silent_hosts` was missing the `localhost` and/or second address of Host "desk".

With only 6 busy loops it passed 20/20, which was not enough load to show the failure.

## Fix

Only `crates/lumen-proto/tests/discover.rs` changed.

- Tests where every probed Host answers or is refused use a 30 s probe timeout (`ANSWER_TIMEOUT`) that is never waited out.
- In the merge test, the silent Host (`silent_until`) holds connections until a watcher sees every answering Host's request counter reach its expected count (`wait_for_hits`). It then closes them without answering and stops listening. It is still dropped, but no timeout is waited out.
- The `< 3 s` assertion is gone.
- `probe_of_a_silent_host_times_out` keeps its 300 ms timeout. It asserts the Timeout carries that value and that it took >= 300 ms (a timer never fires early). The upper bound is dropped.

## Result

- Same 60-loop pinned run: 20/20 pass.
- 200 busy loops pinned: 20/20 pass. Runs took 3.4-4.2 s, so the old < 3 s bound would also have failed.
- Alone, the binary finishes in 0.30 s.

## After the review

The spec review noted that the merge test's silent Host now hangs up instead of timing out, so `discover`'s own timeout path had no test. I added `discover_drops_a_host_that_times_out`: one silent Host, a 300 ms timeout, no Host that answers, so there is nothing to race. Under 200 pinned busy loops it passed 20 of 20.

## Brief's check

Passed 20 of 20. The cold `cargo build --locked --workspace` (in a scratch target dir) was still running through all 20 runs, and it exited 0.

## Tried and failed

Nothing else.

Not verified: none.
