# F10: the lumen-app desktop app

Date: 2026-12-11. Branch `task/F10`.

This adds the first desktop Client. It is a window that lists Hosts, pairs with them, and streams a Desktop with video, audio and input.
Linux is the first target. Windows and macOS compile but were not run.

## What changed

- `crates/lumen-app/` (was only the TLS provider and a version print):
  - `config.rs`: the saved settings, Hosts and Client identity.
    - The config is `lumen.toml` in the platform config dir (directories `ProjectDirs` "lumen").
    - `identity/` holds the Client identity. `hosts/<uniqueid>.der` holds the pinned Host certificate. The uniqueid is cut down to safe characters so it cannot leave that folder.
    - `input.toml` holds the Key combo bindings from lumen-input.
    - Saves go through a temp file and a rename. A broken `lumen.toml` is an error, not a reset.
  - `resolution.rs`: the Stream size.
    - Follow the window, or a fixed WIDTHxHEIGHT.
    - Auto bitrate is 20 Mbps at 1080p60, scaled by pixels per second, between 2 and 150 Mbps.
    - A resize waits 750 ms after the last change, then asks the Host once.
  - `hosts.rs`: the Host list. It merges saved Hosts with Discovery (mDNS, Tailscale peers and addresses you add).
    - Pairing shows a 4-digit PIN. The Host certificate is saved after a good Pairing.
    - Connect tries each address and checks the Host's pairing state. It then picks the "Desktop" app.
  - `session.rs`: one Stream.
    - It runs `/launch` or `/resume`, then RTSP setup. Auto codec uses HEVC when the Host allows it, and H.264 otherwise. It falls back to H.264 if the Host refuses.
    - Video goes to a decode thread, then to the window. Late frames are dropped and an IDR frame is asked for.
    - Audio has its own socket. Its device runs on its own thread.
    - A settled resize stops the Stream with the control stream disconnected, and starts it again with `/resume` at the new size. The app keeps running.
    - Apollo with a Virtual display is the exception. Apollo makes the Virtual display when the app starts and does not resize it on `/resume` (`ref/apollo/src/process.cpp` ~290, `nvhttp.cpp` resume ~1410). So lumen ends the app (`/cancel`) and runs `/launch` at the new size (`restart_needs_relaunch`). The spec review found this.
    - Input packets go out over the Control stream.
  - `keymap.rs`: maps lumen-input keys to lumen-proto keys.
  - `stats.rs`: one line each second with fps, drops, IDR requests, round trip, Host encode time and decode time. The latency estimate is round trip / 2 + Host encode + decode.
  - `live_check.rs`: the `lumen live-check` command. See Verification.
  - `desktop/` (not built for iOS or Android):
    - A winit 0.30 window with a wgpu 30 surface.
    - The picture is drawn by lumen-render's Presenter.
    - egui 0.38 draws the screens. `ui/hosts.rs` is the Host list with Refresh, Pair, Connect, Forget, the Address field and Settings. `ui/pair.rs` shows the PIN big, with Cancel. Cancel sends the Pairing cancel request.
    - `overlay/stats.rs` shows the one-line stats. `overlay/combo_sheet.rs` shows the Key combo cheat sheet when only the prefix is held for 0.5 s.
    - Keys go through lumen-input's combo engine. Numpad, F13-F24 and IntlBackslash go straight to the Host, because lumen-input has no names for them.
    - Mouse: the pointer maps to the picture through the Presenter. While Input grab is on, relative motion is sent instead.
    - Actions: toggle Input grab, fullscreen, quit (`/cancel`), stats, and paste the clipboard as typing.
    - Next display and Portrait mode are not wired. Portrait is F11, and the system key grab is F13.
  - UI follows option A in `docs/ux.md`. That is the recommended option. The person has not yet picked from K1, so F19 is still waiting.
  - Logging uses tracing-subscriber. The level comes from `LUMEN_LOG` (warn by default).
- `crates/lumen-app/tests/app_state.rs` (new): 18 tests for the Host list, resolution negotiation and resize settling, plus the unit tests.
- `scripts/live-check.sh` (new): builds release and runs `lumen live-check` for 10 s.
  - The check pairs first when needed. It shows the PIN to type on the Host.
  - Command: `lumen live-check <host[:port]> [--seconds N] [--size WxH] [--fps N] [--config DIR]`.
- `lumen connect <name|uniqueid|address>`: opens the window and streams a paired Host at once. It was added for testing in a headless compositor. It is also useful for shortcuts.
- `Cargo.lock`: the new dependencies.

Video encryption is not requested (`StreamConfig.encrypt_media = false`). lumen-proto's video depacketizer cannot decrypt yet. Follow-up F24 is filed.

## Verification

- `cargo test -p lumen-app`: 18 tests in `tests/app_state.rs` pass, plus the unit tests.
  - They cover Host list persistence, upsert merge, certificate paths, identity kept, Discovery config, resolution negotiation, resize settle, fullscreen and minimise, auto bitrate, codec choice and when a resize relaunches the app.
- clippy is clean. rustfmt is applied to lumen-app.
- Live check against the virtual Test host (Sunshine 2026.1210 in Docker, 127.0.0.1:57989, see `docs/test-host.md`). The build was debug, with its own config dir in the scratchpad.
  - Paired with `scripts/test-host/pin.sh`.
  - Streamed 1280x720 H.264 with the ffmpeg-vaapi decoder. 605 frames in 10.2 s, 60.3 fps on average.
  - Latency about 11 ms (round trip 1 ms, Host encode 6.2-6.7 ms, decode 3-6 ms). No drops after the first second.
  - Later runs with the saved Pairing gave 60.0 fps and 10-13 ms.
- GUI in a headless sway session (`WLR_BACKENDS=headless`), with grim screenshots:
  - The Host list rendered. See [host-list.png](host-list.png). The green status dot shows as an empty box in that screenshot. That is a missing font glyph. The dot is now a painted circle.
  - `lumen connect lumen-test-host` streamed the Test host's desktop.
  - Resizing the output from 1280x800 to 1600x900 made lumen set the Stream up again at 1600x900. The log says "setting up the Stream width=1600 height=900". The picture filled the new size. See [stream-1600x900.png](stream-1600x900.png).
  - The Stream kept going past Sunshine's 10 s ping timeout.
- Cross checks:
  - `cargo check -p lumen-app --no-default-features` for `x86_64-pc-windows-gnu` passes.
  - The same check for `aarch64-apple-darwin` passes. ring's C files were stubbed out with a fake CC. This machine has no Apple SDK, and `cargo check` does not link.
  - `scripts/check-targets.sh` (host, `aarch64-apple-ios`, `aarch64-linux-android`) passes.
- The Test host was stopped afterwards with `down.sh`, as it was before.

## Problems

- The egui fonts are behind the `default_fonts` feature in egui 0.38. The first screenshot showed only empty boxes. The feature is now on.
- egui's texture deltas must be applied even when no surface texture comes. Dropping them panicked in debug builds.
- With no audio device, or with audio off, the audio socket did not ping the Host. Sunshine then ended the Stream after 10 s ("Initial Ping Timeout"). The audio socket now always runs.
- The first stats window was empty, because the tokio interval ticks at once. That gave a bogus 8000 fps line.
- On this machine, audio goes through PipeWire with cpal's ALSA backend and a 240-frame device buffer. After the first underruns, cpal reported "alsa::poll() returned POLLERR" about 95,000 times in 3 s. The code is in lumen-audio's `output.rs`, outside this task. Filed as B4.

## Not verified

- Windows and macOS were only compiled. There was no machine to run them. The macOS check used stubbed ring C code. The manual GitHub CI workflow covers both.
- Apollo and its Virtual display following the window. No Apollo Host was used, because the Windows VM is not set up for Streams. Only Sunshine ran, on a fixed Xvfb display, where the picture is scaled.
- Keyboard and mouse reaching the Host. The headless compositor has no input devices to inject keys, and the Test host has no `/dev/uinput`, so input bytes cannot be seen. For the same reason, the Key combo cheat sheet and the stats overlay were not seen on screen.
- Audio by ear. The Test host's audio is a null sink, and the headless session had no audio device.
- mDNS and Tailscale Discovery in the GUI. They were turned off in the test config, so no probe reached the person's own Hosts.
- The fullscreen toggle. It needs a Key combo, as above. The resize path it uses was checked.
- A remote Host over Tailscale.

## Follow-ups

- B4: the lumen-audio POLLERR flood, and the 5 ms device buffer.
- F24: decrypt video in lumen-proto, then turn `encrypt_media` back on.
