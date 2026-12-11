# F4 video and audio streams with FEC

## What was done

The lumen-proto crate now reads the video and audio Streams from a Host, and repairs lost packets with forward error correction (FEC).

- `crates/lumen-proto/src/fec.rs` is our own Reed-Solomon code over GF(2^8), polynomial 0x11D. It matches the nanors library that Sunshine and Apollo use. The video parity matrix is nanors' GameStream Cauchy matrix. The audio parity uses the Host's fixed 2x4 matrix. No new crate was added: reed-solomon-erasure uses a different (Vandermonde) matrix and could not rebuild real Host packets. A unit test checks the parity bytes against output from nanors itself (see Spec review).
- `crates/lumen-proto/src/video.rs` parses video packet headers and rebuilds each FEC block from parity. It strips the frame header, trims padding, and emits a frame. If a loss cannot be repaired, it asks the Host for an IDR frame once and drops frames until one arrives. `receive_video()` runs this on a UDP socket, pings the Host every 500 ms, and sends events on a channel.
- `crates/lumen-proto/src/audio.rs` depacketizes Opus audio with FEC packets and decrypts it with AES-128-CBC. It emits frames in sequence order, and it emits a lost marker for gaps it gives up on. `receive_audio()` works like the video loop.
- `crates/lumen-proto/tests/stream_fec.rs` holds nine tests. A test Host packetizer follows Sunshine's `stream.cpp` step by step. The tests drop packets, shuffle them, and check the exact frames. They also cover a lost frame, a lost block, a frame too big for FEC, and audio with encryption, drops and a 16-bit sequence wrap.
- Gate: 21 unit tests and 9 stream tests pass. Clippy is clean on the new files.

## What failed on the way

- An early-loss shortcut fired by mistake when packets arrived out of order. It was removed. A loss is now known when a later frame starts.
- The first version gave up a block as soon as a packet from the next block arrived. Now all blocks of the current frame are held at once. Reordering is allowed within a frame, but not across frames.
- Audio took its shard out of the block when a frame was emitted, so recovery had too few shards. The shard is now cloned.
- Audio started at the first packet seen, even if that packet was out of order. It now starts at that packet's block.
- `cargo fmt` reformatted other files in the crate. Those files were restored.

## Decisions

- Video encryption (the AES-GCM prefix, optional in Sunshine) is not done. The brief only asked for audio decryption.
- Reference-frame invalidation is not done. Only IDR requests are sent. This is simpler and enough for desktop use.
- Loss is detected when the next frame starts, or after 100 ms with no packet (`FRAME_TIMEOUT`) when the Host goes quiet in the middle of a frame.
- The workspace gate once failed in `lumen-audio`'s ring test, which depends on timing (it passed alone 3 times). Filed as B3 (critical); this task does not touch that crate.
- The ping payload and the IDR request message belong to the RTSP and control tasks. This code takes the ping payload as a parameter and emits `RequestIdr` as an event.

## Spec review

A fresh reviewer read the diff and the brief. These were fixed:

- The loss tests used the crate's own encoder, so a wrong matrix could pass. Fixed: nanors' `rs.c` from `ref/moonlight-common-c` was compiled in a scratch folder, not linked into lumen. A small C program printed parity bytes for fixed inputs (5+3, 21+5, and the audio 4+2 matrix). The test `parity_matches_the_hosts_nanors_output` in `fec.rs` checks the Rust encoder against those bytes. They match byte for byte.
- A frame cut off when the Host goes quiet was held forever. Fixed: `VideoDepacketizer::expire()` and `has_pending()` were added. `receive_video` expires a partial frame after 100 ms with no packet (`FRAME_TIMEOUT`).
- Packets without the RTP extension bit are now dropped. The Host always sets it, and payload offsets rely on it.
- Packets longer than the packet size (likely video encryption) are dropped with one tracing warning, not silently.
- Audio joined mid-block no longer reports packets before the first one received as lost. Audio gaps are now given up once packets from 2 blocks later arrive (was 3), so less waiting behind a gap.
- The 44-byte 0x81 frame header branch was removed. Sunshine and Apollo never send it.
- Kept, though the brief did not name them: Cargo.toml (aes dependency, tokio sync feature) and the lib.rs module lines, which the code needs. The UDP ping in the receive loops, because the Host sends nothing without it. The IDR request after 120 dropped frames, which is part of the IDR request on loss.
- Kept on purpose: reorder is tolerated within a frame, not across frames, as moonlight-common-c does. One packet of frame N arriving after frame N+1 starts loses frame N.

## Not verified

- No live check against a real Sunshine or Apollo Host. AGENTS.md forbids real Hosts in tests. The match with nanors' matrix was checked by reading nanors' source, not by recorded packets.
- The socket loops in `receive_video` and `receive_audio` have no tests. They are thin async wrappers.
- `cargo check -p lumen-proto` passes for x86_64-pc-windows-gnu, aarch64-apple-darwin, aarch64-apple-ios and aarch64-linux-android. Only Linux tests were run.
