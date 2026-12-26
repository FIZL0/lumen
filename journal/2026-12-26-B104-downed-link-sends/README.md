# B104: a send the downed link refuses ended the Control stream at once

Date: 2026-12-26. Branch `task/T158`, worked together with T158. Follow-up of B101.

When the link is down or changing, the OS refuses the send itself. The control thread ended the Control stream at
once, so link_watch never got its 4 s and lumen did not reconnect.

## Before

- The OS refuses a send with `NetworkUnreachable`, `HostUnreachable`, `NetworkDown` or `AddrNotAvailable`.
- rusty_enet's `service()` returns that error, and the control thread (`crates/lumen-proto/src/control.rs`) ended
  the Control stream with `Disconnected` at once.
- Reproduced offline on Linux with a mock socket whose sends fail with `NetworkUnreachable`: "got Disconnected
  1.017689ms after the link went down", both for good and for 1 s.

## The fix

- `is_link_error` in `crates/lumen-proto/src/control.rs` now counts these four kinds, besides `ConnectionReset`, as
  a lost datagram. link_watch decides.
- Other socket errors (e.g. `PermissionDenied`) still end the Control stream.
- While first connecting, errors still fail at once, as before.
- The debug log line now says "a control datagram did not get to the Host".

Why it is safe for ENet: read in rusty_enet 0.4.1, a failed send is handled after the command was moved to the sent
list. Reliable commands are sent again after their timeout, like any lost packet.

## Tests

`crates/lumen-proto/src/control_refused_port_tests.rs`:

- refused for good gives `Lost` after link_watch's silence;
- refused for 1 s keeps the Stream;
- a list test for which error kinds count.

All 5 tests in the file pass. 3 of them failed on the old handling.
`cargo check -p lumen-proto --target x86_64-pc-windows-gnu` passes.

## Not verified

- A real link that goes down on a real device. The OS errors come from the mock socket, not from a real network
  change.

## Found, not fixed

- None new. The video and audio sockets are B103, already filed.
