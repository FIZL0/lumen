# B125: the RTSP sequence number goes on over the tries of one key

Within one connect, the Client used to start the RTSP sequence number at 0 again on each try, with the same key. Now
one key and one count go through every try of a connect.

## Cause

`launch()` in `crates/lumen-app/src/session.rs` makes one key per connect. It may run `setup_stream` several times with
that key: when the Host refuses 4:4:4 and the Client tries 4:2:0, when the Host does not offer HEVC and the Client tries
H.264, and while it waits for a Held session. Each `setup_stream` started its sequence number at 0 again.

The AES-GCM nonce is made from that number. So two different ANNOUNCE messages were sealed with the same key and nonce.

## What changed

- `crates/lumen-proto/src/rtsp.rs`: a new `RtspSealer` holds the key and the last number used. A new
  `setup_stream_with` takes it. `setup_stream` stays, for one handshake per key, as the examples and tests use it.
- `crates/lumen-app/src/session.rs`: `launch()` makes one `RtspSealer` per connect and passes it to every try.
- `crates/lumen-app/tests/mock_host`: the mock Host can refuse ANNOUNCE messages. It records the number and the
  contents of each encrypted message.
- `crates/lumen-app/tests/rtsp_sequence.rs` (new): the tests.

## Decisions

- CSeq still starts at 1 in each handshake. It is inside the sealed message and is not part of the nonce.
- No new key for each try. That would need another `/resume`, and a Host with a pending session ignores it.
- The tests are stricter than the bug needs. No number may appear twice at all, not even with the same contents.
- A decoder that refuses 4:4:4 (B120) sets up the Stream anew with a new key, so it was never affected.

## Why B123's check missed it

The task's "still broken after B123" was added automatically. B123 was about an app left running after a failed
connect. Its tests in `tests/failed_connect_app.rs` only look at HTTP requests (`/launch`, `/cancel`). The mock Host
spoke plain RTSP there, so there was no sequence number to look at.

## Checked

Before the fix, on main's `session.rs`, `cargo test -p lumen-app --test rtsp_sequence` failed 2 of 2:

- `a_refused_444_and_the_420_after_it_share_no_sequence_number`: "OPTIONS uses sequence number 1 again". The list shows
  1 to 6, with ANNOUNCE as 6. Then 1 to 7, with the second, different ANNOUNCE as 6 again.
- `h264_after_a_missing_hevc_shares_no_sequence_number`: 1, 2, then 1 to 7.

After the fix both pass. So do `retry_after_failed_connect`, `failed_connect_app`, `stream_restart` and all
lumen-proto tests.

Live check on a Test host (Sunshine, software encoder, no HEVC). It ran in its own container on port 58189, and the
container was removed afterwards. A temporary example, not committed, tried HEVC and then H.264 with one `RtspSealer`:

- First try: `CodecUnsupported(Hevc)`, last number 2.
- Second try: worked, last number 9, and the Control stream connected.

So Sunshine accepts a handshake that does not start at 1.

## Not verified

- Apollo, live. Its `rtsp.cpp` takes the number from the message header, as Sunshine does, but it was only read.
- A real Host that refuses an ANNOUNCE (4:4:4) and then takes 4:2:0. Only the mock Host did that. The live run had the
  HEVC case.
- The 4:4:4 test does not run on macOS, where lumen asks for no 4:4:4 in H.264. The HEVC test does run there.

## Spec review

Nothing missing or wrong in the code. It asked that the journal say why B123's check missed the bug: see above.
