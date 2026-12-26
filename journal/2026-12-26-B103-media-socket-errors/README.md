# B103: a closed media port ended the video Stream, and audio went silent without a word

Date: 2026-12-26. Branch `task/B103`.

The video and audio sockets are connected UDP sockets. When the Host's port was closed for a moment, or the link was
down, the socket returned an error: video ended the Stream with "the video stream stopped" instead of letting
link_watch decide, and the audio task stopped silently, so sound stayed off for that Stream. Those errors now count
as a lost datagram, so link_watch decides and audio keeps going.

## Before the fix: fails on main

Main 02c83ac, Linux.

- `crates/lumen-app/tests/media_port_closed.rs` (a whole Stream against the mock Host, with one media port closed for
  1.5 s then opened again): both tests FAILED. Video: `the Stream goes on, got Ended(Err("the video stream stopped"))`.
  Audio: `the Stream pings the port again` (no ping came back within 5 s).
- `crates/lumen-proto/tests/media_port_closed.rs` (receive_video and receive_audio on their own): both FAILED:
  `the receiver ended: Ok(Err(Os { code: 111, kind: ConnectionRefused, message: "Connection refused" }))`.

Error kinds, measured on Linux with a small throwaway program in a network namespace (`unshare -rn`, dummy interface):

- Closed port: send Ok, the next recv ConnectionRefused.
- Link down, address gone, a new address in its place, or a move to another network: send gives NetworkUnreachable,
  recv nothing. When the old link or address is back, the same socket works again.

## The fix

- New module `crates/lumen-proto/src/media_socket.rs`, function `unless_refused`: ConnectionRefused, ConnectionReset
  (Windows), NetworkUnreachable, HostUnreachable, NetworkDown and AddrNotAvailable count as a lost datagram. Any other
  error still ends the receiver, which matters because background.rs relies on a Stream ending when iOS closed its
  sockets.
- "Host is down" (EHOSTDOWN) counts too, by its number, since Rust has no ErrorKind for it. The spec review found it
  missing: macOS and iOS can give it for a Host on the local network that stops answering.
- Used in `video.rs`, `audio.rs`, and the app's own audio loop in `crates/lumen-app/src/session.rs`. That loop now
  also logs a warning when its socket really fails (it stopped without a word before).
- link_watch on the control stream decides when the Host is gone (4 s of silence).
- It is a function of its own, not control.rs's `is_link_error`, because B104 changes control.rs.
- The mock Host now has a video and an audio port of its own, which a test can close and open
  (`crates/lumen-app/tests/mock_host/media.rs`).

## After

- All four tests in `media_port_closed.rs` pass (two in lumen-app, two in lumen-proto).
- stream_restart (15) and ping_stagger (1) pass.
- The two unit tests in media_socket.rs pass.
- `cargo check -p lumen-proto --target x86_64-pc-windows-gnu` passes.
- Throwaway example (not committed) in such a namespace, link down for 2 s: with video.rs as on main, receive_video
  ended; with the fix, receive_video and receive_audio both went on.

## Not verified

- The error kinds on Windows, macOS, iOS and Android: no run there. ConnectionReset on Windows is B101's inference;
  AddrNotAvailable, HostUnreachable, NetworkDown and EHOSTDOWN were not seen here, only covered by a unit test.
- A real link change on a device. A send refused on the control stream still ends the Stream at once until B104
  lands, so a downed link can still end a Stream that way.
