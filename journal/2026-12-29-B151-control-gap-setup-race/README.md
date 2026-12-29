# B151: the gap test cut the link before the Host had connected

Date: 2026-12-29. Branch `task/B151`.

Result: the fault is in the test's setup, not in the Control stream's resend and not a slow machine. Fixed in
`crates/lumen-proto/tests/control_gap.rs` (`Link::up`): zero no longer counts as settled. No product code changed,
and the 200 ms limit is unchanged.

## Cause
`Link::up` waits until the round trip is 15 ms or less before the test cuts the link. `ControlStream::stats()` reads
zero until the Control stream's thread first reports, so the wait could end at once. The link then went down before
the Host had finished ENet's connect. A Host that is not connected ignores input until ENet's own resend of the
connect gets through, 500 ms and 1500 ms after the start. A trace of a late run (temporary, relay logging every
datagram, not committed) shows the Host's "verify connect" sent again at 500 and 1500 ms, and input getting through
only at 1602 ms.

## Reproduced before the fix
On main's code, on the Linux desktop, with no CPU load: first seen as 1 late run of 24. Both tests of the file, 60
processes at once: 49 of 400 runs FAILED. Traced late waits: 1.0 s gap 501 or 600 ms; 1.25 s gap 251 or 351 ms;
1.5 s gap 2000 or 2100 ms. macOS CI (run 52525319220) had 524 and 357 ms for the 1.0 and 1.25 s gaps: the same
pattern, so the same cause is very likely, but no trace was taken on macOS.

## After the fix
Same command: 0 of 1000 runs failed. 20 of 20 in a row with 16 busy loops on 16 cores (waits at most 100 ms), and
20 of 20 with 64 busy loops (at most 133 ms). With B141's fix taken out (`ResendSocket` not wired in `control.rs`,
put back after), 20 of 20 runs fail. `cargo test -p lumen-proto` passes.

The task's guess, that the busy-machine allowance misses other threads' stalls, was not the cause: the failures come
on an idle machine too, and the test holds at 4 times overload. The allowance is left as it was.

## Why B141's check missed it
B141 ran the test about 10 times after its fix, V19 8 times. The race hits a small share of runs, so all of those
could pass. B38a measured video on a link with no gap, so it could not see it.

## Not verified
- The macOS test job in ci.yml with this fix has not run. It starts on task/B151 after `done` pushes it; the
  session's `finish` line gives the result. No trace on macOS itself.
- `ssh mba` timed out and `scripts/mac-tool.sh` gave no answer, each tried once. ~/.claude/ACCESS.md says the
  MacBook Air is off limits even for read-only checks, so nothing ran on it. runner.toml and the task brief still
  offer it as the `mac` tool. `git push --dry-run` was refused by the runner's git fence; only `done` pushes.
