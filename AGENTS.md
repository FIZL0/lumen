# AGENTS.md

lumen is a remote-desktop client for Sunshine and Apollo hosts, written from scratch in Rust for Linux,
Windows, macOS, iOS and Android. Desktop use comes first and gaming not at all. See README.md for the goals.

## Hard rules

- **A ground-up rewrite.** Don't link moonlight-common-c or any other Moonlight C/Java/ObjC code. Read
  `ref/` (run `scripts/fetch-refs.sh`) to learn the protocol and behaviour, then write idiomatic Rust. Never copy
  code from it into this repo.
- **No gaming features.** No gamepad support, rumble, on-screen game controls or HDR game modes. If the
  protocol needs a field for them, send the neutral default.
- **Cross-platform from day one.** Shared logic goes in plain crates with no platform `cfg`. Platform code
  sits behind a small trait in its own module, and every `cfg` arm (linux, windows, macos, ios, android) must
  compile. Only the platform that is building has to work.
- **Secrets.** Never log or commit pairing PINs, client certificates or private keys. Tests generate their
  own keys and certificates.
- **No real hosts in tests.** Unit tests run offline. Protocol tests use recorded or synthetic packets in
  `tests/fixtures/`. A live-host check must be a separate script that a person runs.
- **Start the `windows-vm` container only as the Apollo test host.** It uses a lot of the person's PC. The person
  lifted the ban for this one use (T116): a task that needs Apollo takes the shared tool (`--needs apollo`),
  starts it with `scripts/apollo-host/up.sh`, runs its live check against it, and stops it with
  `scripts/apollo-host/down.sh` when done. Never start it with `docker start windows-vm` or for anything else.

## Agent notes

- Gate: `cargo test --locked --workspace`. Keep it fast and offline.
- One crate per area (`crates/<area>`), each with its own tests, so that tasks touching different crates can
  run in parallel.
- Planned crates: `lumen-proto` (pairing, serverinfo/applist, launch, RTSP, ENet control, RTP video/audio,
  FEC, input packets), `lumen-crypto`, `lumen-decode` (decoder backends behind a trait), `lumen-render` (wgpu
  presenter, YUV 4:2:0 and 4:4:4), `lumen-input` (key-combo engine, capture, touch-as-trackpad),
  `lumen-audio`, `lumen-app` (winit shell and UI).
- Reference repos in `ref/`: `voidlink` (iOS, Integration branch), `artemis` (Android), `apollo` (host),
  `moonlight-common-c` (protocol), `sunshine` (host), `moonlight-qt` (the upstream desktop client: the
  reference for desktop behaviour, discovery and decoding), `moonlight-android` (upstream of Artemis).
- Artemis is only a reference: lumen forks no client. Host discovery must not depend on mDNS alone, because
  the person's hosts are reached over Tailscale, where mDNS doesn't work.

Tasks: this repo is worked by agent-runner. Use the agent-runner skill (or run `agent-runner guide`): queue work with `agent-runner plan add`, never edit the plan's TODO.md by hand, never merge task/* or wip/* branches. Asked to do something now? Use `agent-runner take "what" --kind K` (a worktree of your own; `--here` brings edits already made along); never edit the main checkout.
