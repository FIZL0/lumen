# T67: A link change in the offline gate

A Stream ends instead of reconnecting when the link changes (the phone moving between Wi-Fi and mobile data,
or a Host reached over Tailscale). T67 adds an offline test for that case. Its passing half is in the gate;
its failing half is ignored until B26 is fixed.

## What I did

- Added crates/lumen-app/tests/link_change.rs and rusty_enet 0.4 as a lumen-app dev-dependency. rusty_enet is
  already in Cargo.lock through lumen-proto, so the lock change is only the new edge.
- The docs/test-host.md test host is a Docker Sunshine, which cannot run in the offline gate. The test plays
  the virtual test host's part with an in-test mock control server (rusty_enet on a local UDP port): it starts
  a Control stream (lumen_proto::control::ControlStream), closes the mock's socket (the Host's address gone) for
  3 s, then serves again on the same port with no memory of the old peer.
- The shell needs a real window, so the test stands in for it with StreamRestarts::after. The window shows its
  reconnecting notice (StatusNotice::busy_restart) and starts the Stream again exactly when that returns
  AfterStream::Restart (crates/lumen-app/src/shell/mod.rs around line 785). The ControlEvent to SessionEvent
  mapping of session.rs `run` is private, so the test restates it in window_answer.
- Two tests:
  - a_link_change_ends_the_old_control_stream passes. The Control stream reports Disconnected about 10.2 s after
    the drop, which is ENet's PEER_TIMEOUT.
  - a_link_change_reconnects_the_stream fails today and is #[ignore]d with the bug id B26: "link_watch notices
    the link change: got Disconnected 10.236198212s after the drop".
- link_watch.rs was not changed. The fix belongs to B26.
- Filed B26 with `agent-runner plan add`, naming the files the fix touches and the check: remove the #[ignore]
  on a_link_change_reconnects_the_stream, then `cargo test -p lumen-app --test link_change` passes offline.
- Gate time: the passing test takes about 11 s.

## Why it fails

link_watch reports Lost only after lumen itself was starved of CPU. A network outage is left to ENet's 10 s
peer timeout, which reaches the window as "the control stream disconnected". StreamRestarts then ends the
Stream, so the person picks the Host again. The fix idea in B26 is to let link_watch also report a Host that
stays silent for a few seconds while lumen runs (pings unanswered), and map that to a restart (/resume) with the
reconnecting notice, keeping the busy-drop restart limit.

## Not verified

- The real phone case (Wi-Fi to mobile data over Tailscale, and a Docker test host's sockets restarting) was not
  run. It needs a phone moving between networks; the offline mock covers the protocol path only.
- The window itself: the notice text on screen is not driven by the test. It needs a real window.
