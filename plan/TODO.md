# TODO — open tasks, in order

Goal: lumen, a ground-up Rust remote-desktop client for Sunshine/Apollo on Linux, Windows, macOS, iOS and Android, built on VoidLink and Artemis ideas: desktop streaming (sharp text, low latency, no gaming), portrait mode, and a configurable key-combo system.

### Next

- [ ] **R1** Protocol map for a Rust rewrite. Run scripts/fetch-refs.sh, then read ref/moonlight-common-c, ref/sunshine and ref/apollo and write docs/protocol.md: the pairing handshake (HTTP/HTTPS ports, every request and its parameters, the PIN/AES/RSA challenge steps), serverinfo/applist/launch/resume/cancel, the RTSP setup (OPTIONS/DESCRIBE/SETUP/ANNOUNCE/PLAY and the SDP attributes the host reads), the ENet control stream and its encryption, the video RTP packets and Reed-Solomon FEC, audio (Opus over RTP, FEC, encryption), the input packet formats (keyboard, mouse absolute/relative, scroll, touch, pen), and which of these Apollo extends (virtual display, clipboard, permissions, server commands). For each part, cite the ref file and function it comes from, and note the version differences lumen must handle. No code. Check: docs/protocol.md covers every section listed, each with ref citations. | files: docs/protocol.md
### Follow-ups

### Parked
