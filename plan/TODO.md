# TODO — open tasks, in order

Goal: lumen, a ground-up Rust remote-desktop client for Sunshine/Apollo on Linux, Windows, macOS, iOS and Android, built on VoidLink and Artemis ideas: desktop streaming (sharp text, low latency, no gaming), portrait mode, and a configurable key-combo system.

### Next

- [ ] **R2** Desktop feature inventory from VoidLink and Artemis. Run scripts/fetch-refs.sh, read ref/voidlink (iOS) and ref/artemis (Android), and write docs/features.md listing every feature that matters for desktop work rather than games: portrait/rotation and how Artemis asks Apollo for the client resolution and orientation, the virtual display, clipboard sync, the touch modes (trackpad, direct touch, multitouch gestures), VoidLink's custom swipes and keyboard toolbar, the special-key and shortcut handling, the frame pacing, and the stats overlay. For each one, say where it lives in the ref, how it works, and whether lumen should adopt it, adapt it or drop it (gaming-only features get dropped). End with a ranked list of what to build. No code. Check: docs/features.md has an entry for each feature with a ref path and a verdict. | files: docs/features.md
- [ ] **R1** Protocol map for a Rust rewrite. Run scripts/fetch-refs.sh, then read ref/moonlight-common-c, ref/sunshine and ref/apollo and write docs/protocol.md: the pairing handshake (HTTP/HTTPS ports, every request and its parameters, the PIN/AES/RSA challenge steps), serverinfo/applist/launch/resume/cancel, the RTSP setup (OPTIONS/DESCRIBE/SETUP/ANNOUNCE/PLAY and the SDP attributes the host reads), the ENet control stream and its encryption, the video RTP packets and Reed-Solomon FEC, audio (Opus over RTP, FEC, encryption), the input packet formats (keyboard, mouse absolute/relative, scroll, touch, pen), and which of these Apollo extends (virtual display, clipboard, permissions, server commands). For each part, cite the ref file and function it comes from, and note the version differences lumen must handle. No code. Check: docs/protocol.md covers every section listed, each with ref citations. | files: docs/protocol.md
### Follow-ups

### Parked
