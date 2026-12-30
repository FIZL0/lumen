# T201: another program could take the Fake Host's port before it started

Date: 2026-12-29. Branch `task/T201`.

Result: the race is in the UI lab, not in the test's timeout. `Lab::add` now keeps the port bound and hands the
listener to the Fake Host, so no other program can take it in between. `free_port` is gone. No timeout changed.
Changed: `crates/lumen-app/src/lab.rs` (`Lab::add`, `Lab::start_on`), `crates/lumen-app/src/lab/host.rs`
(`FakeHost::start_on`), and `crates/lumen-app/tests/chroma_fallback.rs` (`Bench::new` now asserts the Fake Host
started and prints `lab.errors` if not). The fix sits outside the one file the task named because the race is in
the lab, and the other tests that add a Fake Host (`lab.rs`, `stop_app.rs`, `failed_connect_app.rs`) had it too.

## Cause
`Lab::add` picked a free port with `free_port()`, which bound `127.0.0.1:0` and closed it again. It then made the
app's RSA key (`app_store.identity()`, seconds in a debug build, longer under load). Only after that did
`FakeHost::start` bind the port. Any other program or test could take the port in that window. The Fake Host then
did not start. `Lab` only noted it in `lab.errors`, which the test did not look at, and `connect` reached the other
program. CPU load only makes the window longer.

The failure seen in the gate: `a_decoder_whose_444_pictures_come_out_as_errors_gets_420` at line 160
(`hosts::connect`, "connects"). Its error text was not kept.

## The timeout guess
The task guessed `REQUEST_TIMEOUT` (5 s). The data does not support it. With CPU load only, before the fix: 11 runs
one at a time beside 48 busy loops on 16 cores (cut off by a 580 s limit), and 121 runs, 16 at once, at load about
100 (also cut off by the limit). 0 failures in either.

## Reproduced before the fix
A small script (temporary, not committed) bound listeners on `127.0.0.1:0` at a steady rate and kept each one for
2 s, beside 16 busy loops, with 4 test processes at once:
- 300 binds/s: 3 of 20 runs failed.
- 1500 binds/s: 18 of 20 runs failed.

All failures at line 160, with: "could not reach the Host: error sending request: client error (SendRequest):
connection error: Connection reset by peer (os error 104)".

## After the fix
Same commands: 300 binds/s, 40 of 40 passed. 1500 binds/s, 20 of 20 passed. The task's check, one run after
another beside 16 busy loops (load about 25) and 1500 binds/s: 20 of 20 passed in a row. `lab.rs` and `stop_app.rs` tests pass.

## Left as is
A Fake Host that is turned off gives its port back. Turning it on again (`set_online`, `set_slow`, reopening the
lab) binds the saved port, so another program can still have it then. `lab.errors` reports that case.

## Not verified
- That the one original gate failure was this race. Its error text was not kept. It is the likely cause (same
  line, and the only failure reproduced), not proven.
