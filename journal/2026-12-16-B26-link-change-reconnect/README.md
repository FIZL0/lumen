# B26: a Stream ends instead of reconnecting when the link changes

Date: 2026-12-16. Branch `task/B26`.

## Before: reproduced on main's code

Command: `cargo test --locked -p lumen-app --test link_change -- --include-ignored` (T67's offline test: a mock
Host's control port goes away for 3 s and comes back on the same port with no memory of the peer).

```
test a_link_change_ends_the_old_control_stream ... ok
test a_link_change_reconnects_the_stream ... FAILED
link_watch notices the link change: got Disconnected 10.234440656s after the drop
```

So the check fails on main the way the report says: the link change reaches the window as ENet's generic
"the control stream disconnected" after its 10 s peer timeout, and `StreamRestarts` ends the Stream.

## Why B18's check missed it

B18's check (`BUSY_TARGET=all scripts/audio-check.sh`) starves all of lumen of CPU while the network stays up.
That is the only case B18's `LinkWatch` reports: it counts silence only after lumen itself did not run
(`HOST_MAY_DROP`), and its own docs and test (`a_network_outage_without_a_stall_is_left_to_enet`) left a network
outage to ENet on purpose. A link change has no stall, so nothing in B18's check went near it.

## The fix

- `crates/lumen-proto/src/link_watch.rs`: `LinkWatch` also remembers when it last heard from the Host. A Host
  that sends nothing for `HOST_SILENT` (4 s) of lumen's running time is reported as `LinkState::Lost`, with
  `stalled` set to the time lumen did not run (under `HOST_MAY_DROP`, often zero). Time lumen did not run is
  not counted as silence, so B18's busy-drop rule and this one stay apart. The Client pings every 100 ms on a
  reliable channel and every datagram (ENet's acknowledgements too) counts as hearing, so 4 s of silence is
  about 40 unanswered pings.
- `crates/lumen-proto/src/control.rs`: the log line says which kind of loss it was.
- `crates/lumen-app/src/session.rs`: `dropped_while_busy(stalled)` tells the two apart; `lost_stream_message`
  says "the Host stopped answering: the network changed or broke" for a link loss (the busy text is unchanged).
- `crates/lumen-app/src/stats.rs` + `shell/mod.rs`: the restart notice for a link loss is "The network changed
  and the Host stopped answering: reconnecting…" instead of the "too busy" one. The restart itself is the same
  `/resume` path as a busy drop, and shares its limit (`MAX_RESTARTS` in `RESTART_WINDOW`).
- `live_check.rs` prints `lost_stream_message` instead of its own copy of the busy text (same words for a busy
  drop).

Choice: 4 s for `HOST_SILENT`. Under ENet's 5 s minimum (so a reconnect starts before the Host's own peer
timeout would matter) and well under lumen's 10 s, but long enough that a short Wi-Fi hiccup does not restart.
A restart that comes too soon (the link is still down) fails and ends the Stream as before. Retrying a failed
restart is not part of this task.

## After

- `a_link_change_reconnects_the_stream` no longer ignored; it also checks the loss comes before
  `PEER_TIMEOUT`. Result: see below.
- `crates/lumen-proto/tests/link_watch.rs`: the outage test now expects `Lost` after exactly `HOST_SILENT`; a
  short stall is not counted as silence; a Host silent for less than `HOST_SILENT` again and again keeps the
  Stream.

## Not verified

- A real link change (a phone moving between Wi-Fi and mobile data with a Host over Tailscale): needs the
  person's phone and Host. The offline mock stands in for it.
- How a real Sunshine/Apollo Host takes the `/resume` from a new address while it still holds the old ENet
  peer: needs a live Host (the Windows VM is off limits to agents).
