# B101: a refused control datagram ended the control stream, so on Windows link_watch never reconnected

Date: 2026-12-26. Branch `task/B101`.

On Windows, a link change ended the Stream at once instead of letting link_watch reconnect. The cause is inferred:
a control datagram to a closed Host port made Windows return `ConnectionReset` on a later receive, and the control
thread ended the control stream on any socket error. B101 counts that error as a lost datagram, so
link_watch decides. Fixed and checked offline on Linux; the Windows check is not done yet.

## Before: failed on windows-latest, on main 5ba768e

CI run 51930059703 (`ci.yml`, windows-latest):

```
test a_link_change_reconnects_the_stream ... FAILED
link_watch notices the link change: got Disconnected 3.0027583s after the drop
```

The other test in `tests/link_change.rs` passed.

## Cause (inferred)

- Windows gives a UDP socket `WSAECONNRESET` (`ErrorKind::ConnectionReset`) on a later receive after a datagram
  reached a closed port. Linux gives an unconnected socket nothing.
- rusty_enet's `service()` returns that error, and the control thread (`crates/lumen-proto/src/control.rs`, `run`)
  treated every socket error as the end: `Disconnected` at once. So link_watch never got its 4 s of silence.
- The task's earlier guess (a disconnect when the Host port answers again) does not fit the timing: the event was
  already queued when the test looked, 2.8 ms after its 3 s wait.

How sure: the Windows error code was not seen. The CI log has no tracing output. It is inferred from the code (only
an ENet disconnect or a socket error gives `Disconnected`), from the timing, and from known Windows behaviour. The
Linux test below fails with the same symptom.

## Why B26's check missed it

B26's check ran only on Linux, where a closed port gives no socket error. `ci.yml` is manual and was not run on
Windows for B26.

## Test on the old handling, on Linux

`crates/lumen-proto/src/control_refused_port_tests.rs`: a socket that plays Windows (it returns `ConnectionReset`
after a refused send). `run` was made generic over the socket for it.

- Old handling: both tests FAILED, "got Disconnected 1.054669ms after the port closed".
- After the fix: both pass. The link loss comes as `Lost`, about 4 s after the drop; a port refused for 1 s keeps the Stream.

## The fix

`is_link_error` in `crates/lumen-proto/src/control.rs`: `ConnectionReset` counts as a lost datagram while the
Stream runs; link_watch decides. Other socket errors still end it. While first connecting, errors still fail at
once, as before.

Spec review: the fix first took the network-unreachable kinds too, which the task did not ask for: taken out and
filed as B104. The test's lower time bound could fail on a busy machine: loosened to half of `HOST_SILENT`.

## After

- `tests/link_change.rs` on Linux: 2 passed.
- `crates/lumen-proto/src/control_refused_port_tests.rs`: both tests pass (see above).
- `cargo check -p lumen-proto --target x86_64-pc-windows-gnu`: passes.

## Tried, did not work

- Wine 11.23 with a small program sending to a closed port gives WouldBlock, not ConnectionReset, so Wine cannot
  stand in for Windows.
- Running CI on this branch: the git fence refuses `git push` from this worktree, and a workflow runs only from a
  pushed ref. The Windows VM is allowed only as the Apollo test host.

## Not verified

- The test on real windows-latest, so the cause stays inferred until then. T158 runs it in CI once B101 is on main.
- A real link change on a Windows computer.

## Found, not fixed

- The video and audio sockets also end the Stream on any socket error. Read from the code, not reproduced: they are
  connected UDP sockets, so a closed Host port gives `ConnectionRefused` on Linux and macOS too. Filed as B103.
- A send that a downed link refuses still ends the control stream at once, on any OS. Read from the code: B104.
