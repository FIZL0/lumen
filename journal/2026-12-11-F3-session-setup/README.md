# F3 Stream setup

Task F3 built the RTSP handshake and the ENet control stream in `lumen-proto`, so a Client can set up a Stream with a Host.

## What was done

- `crates/lumen-proto/src/rtsp.rs`: the RTSP handshake (OPTIONS, DESCRIBE, SETUP audio/video/control, ANNOUNCE, PLAY), one TCP connection per request. `rtspenc://` requests are sealed with AES-128-GCM (IV from the sequence number LE, with `'C'`/`'H'` and `'R'`).
- `StreamConfig` covers size (portrait such as 1080x1920), fps, bitrate, codec (H.264, HEVC, AV1), 4:4:4 (sent as `chromaSamplingType`), full-range colour, remote, packet size, `encrypt_media` and audio channels.
- `HostCapabilities` is parsed from DESCRIBE. `negotiate_encryption` requires control v2, and encrypts video and audio when the Host supports it and the Client wants it or the Host requests it.
- `announce_attributes` and `announce_sdp` follow moonlight-common-c's SdpGenerator for Hosts at 7.1.431 or later. That is the minimum lumen supports, so no older path is written.
- `setup_stream()` returns `StreamSetup` (ports, ping payloads, connect data, encryption, packet size).
- `crates/lumen-proto/src/control.rs`: the ENet control stream uses the `rusty_enet` 0.4 crate, a pure-Rust port of ENet 1.3.17 (the version moonlight-common-c builds on, no dependencies). It was chosen over a minimal ENet in `control/enet.rs`. It runs on its own thread with a 1 ms poll loop and reports events on a tokio channel.
- Control messages: `ControlCipher` (v2 envelope 0x0001, jumbo 0x0002, sequence from 0). START A, then START B, both reliable on channel 0; START B is sent without waiting for START A's ack, relying on ENet's in-order delivery. Ping 0x0200 every 100 ms. Per-frame FEC status 0x5502 (unsequenced). IDR request 0x0302 on urgent channel 1. RFI 0x0301. Input 0x0206. Termination 0x0109, parsed into `TerminationReason`. An ENet disconnect is reported as `Disconnected`. `LinkStats` (RTT, variance, loss) comes from ENet.
- No loss report 0x0201 is sent. moonlight-common-c sends only the periodic ping and FEC status to Sunshine Hosts, so "periodic reports" here means ping (ENet RTT) plus per-frame FEC status.
- `Content-length` is sent with that exact spelling. Sunshine matches the header name case-sensitively.

## Tests

- `crates/lumen-proto/tests/session_mock.rs` runs an in-test mock Host. It serves encrypted RTSP with its own AES-GCM framing, written from the doc and not from lumen's code, and a rusty_enet control endpoint.
- It checks request order, CSeq, sequence numbers, the Session header, and the ANNOUNCE SDP for a 1080x1920 portrait 4:4:4 HEVC request. It also checks Sunshine's required attributes, START A/B order, pings, IDR on channel 1, graceful termination and ENet disconnect.
- Refusal tests cover no HEVC and no control encryption. A connect-pending test is included.
- Unit tests are in `rtsp.rs` and `control.rs`.
- `cargo check` passes for x86_64-pc-windows-gnu, aarch64-apple-darwin, aarch64-linux-android and aarch64-apple-ios.
- The first test run passed.

## Format note

`docs/protocol.md` section 4.4 says the packet size drops by 28 (sizeof ENC_VIDEO_HEADER) when video is encrypted. The header struct is 12 + 4 + 16 = 32 bytes (`ref/moonlight-common-c/src/Video.h`), and 1392 - 28 is not a multiple of 16. The code uses 32. A docs follow-up task is filed to correct protocol.md.

## Not verified

- No real Sunshine or Apollo Host was used. Tests do not touch a live Host, and a live check needs the test host.
- rusty_enet's wire format against the Host's ENet (moonlight's patched 1.3.17) is assumed from both being 1.3.17. No capture proves it. The mock uses rusty_enet at both ends, so it cannot catch an ENet wire difference.
- The 10 s connect timeout path is not exercised in tests.
- Apollo-specific control types (0x3000-0x3002) arrive as generic `Message` events. Nothing handles them yet.
