# T22: a live check of Stream setup against the virtual test host

Date: 2026-12-11. Branch `task/T22`.

This adds a live check of F3's Stream setup (RTSP Stream setup and the ENet control stream) that a person can run against the virtual test host in `docs/test-host.md`.
It is the first proof that rusty_enet talks to the Host's ENet.

## What changed

- `crates/lumen-proto/examples/stream_live.rs` (new):
  - Usage: `stream_live <host> <http-port> <pairing-dir> [<PIN>]`.
  - The pairing dir holds the Client identity and `host-cert.der`, the Host certificate saved at pairing. No code saved the Host certificate before, so "saved Pairing material" means this file.
  - With no saved Pairing and a PIN given, it pairs first (as `pair_live` does) and saves the certificate.
  - Calls HTTPS serverinfo, which must show PairStatus 1.
  - Picks the "Desktop" app, or the first one listed.
  - Runs `/launch` with a random Stream key, then `rtsp::setup_stream` (1280x720 at 30 fps, 5 Mbps, H.264).
  - Prints the ports, encryption, packet size and Host flags.
  - Runs `control::ControlStream::connect`, then waits until ENet's round-trip estimate moves off its 500 ms starting value, which is the first acknowledgement from the Host.
  - Keeps the control stream up for 2 s, disconnects, then sends `/cancel`.
  - Prints no PIN, Stream key or certificate.
  - `/cancel` now tries up to 4 times (see Problems).

## Verification

Run on 2026-12-11 against the virtual test host (Sunshine 2026.1210, AppVersion 7.1.431.-1, 127.0.0.1:57989):

- Pairing via `scripts/test-host/pin.sh` worked.
- Two runs with the saved Pairing, both succeeded. Output:
  - Session URL scheme `rtspenc`.
  - Video port 57998, audio 58000, control 57999.
  - Encryption control and audio (0x5).
  - Packet size 1392.
  - Connect data given.
  - Host feature_flags 0x2, encryption supported 0x5, requested 0x1. Video encryption is not requested, which matches the software encoder.
  - Control stream connected.
  - First ENet round trip after 2-51 ms, rtt 1-3 ms, loss 0.
- Sunshine logged CLIENT CONNECTED and CLIENT DISCONNECTED.
- The round trip is mostly the ENet connect handshake (CONNECT, then VERIFY_CONNECT), refined by the acknowledgements of START A and START B. The app-level periodic ping gets no reply from the Host.
- The test host was stopped before and again afterwards (`down.sh`, no purge).
- `cargo build --locked -p lumen-proto --example stream_live` passes, and clippy is clean.

## Problems

- The first `/cancel` timed out: "the Host did not answer within 5s".
  - Sunshine's `/cancel` handler calls `rtsp_stream::terminate_sessions`, which waits for the session to end.
  - The session only ends at the Host's "Initial Ping Timeout", about 10 s after it starts, because the example sends no video or audio UDP pings.
  - HostClient's request timeout is 5 s.
  - Fix in the example: try `/cancel` up to 4 times. In the run after the fix, the second try got "the Host ended the session".
- For later Stream work: once the video and audio pings are sent, `/cancel` should answer at once.
  - The other option is a longer timeout on `HostClient::cancel` in `http.rs`. That file is not changed here.

## Not verified

- Apollo. That needs the Windows VM with its UDP ports published, which needs the person's OK to recreate it.
- A remote host over Tailscale.
- The video and audio streams. They are out of scope for this task.
