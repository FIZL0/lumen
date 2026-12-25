# B80 First audio ping apart from the first video ping

## What was done

- Cause: Apollo 0.4.6's UDP listener (`ref/apollo/src/stream.cpp`, `recv_func_init`) receives the video and audio pings
  into one shared `udp::endpoint peer`. lumen's `receive_video_with_key` and `receive_audio` both pinged on their first
  interval tick, at the same instant. When both pings were readable together, Apollo recorded one socket's port for
  both streams. Apollo reads only the first ping of each stream for the peer address (`recv_ping`), so only the first
  pings matter.
- Fix: `crates/lumen-proto/src/audio.rs` gets `AUDIO_PING_DELAY`, half of `PING_INTERVAL` (250 ms). `receive_audio` uses
  `interval_at(now + AUDIO_PING_DELAY, PING_INTERVAL)`, so its first ping lands midway between the first and second
  video pings. Both keep pinging every 500 ms. `video.rs` is unchanged. The lumen app's own audio ping loop
  (`start_audio` in `crates/lumen-app/src/session.rs`) waits the same delay.
- Cost: audio starts about 250 ms later. The first audio packet comes about 300 ms after the start, not about 45 ms.
- New test `crates/lumen-proto/tests/ping_stagger.rs`. It runs both receivers on tokio paused time against local UDP
  sockets. It checks that the first audio ping is at least 100 ms after the first video ping and at least 100 ms before
  the second, and that both keep a 500 ms interval.
- Added tokio's `test-util` feature to lumen-proto's dev-dependencies for paused time (`crates/lumen-proto/Cargo.toml`).
  `Cargo.lock` is unchanged.

## Reproduced

- Unit test: on main's code the test fails with "first audio ping at 0ns, first video ping at 0ns: less than 100ms
  apart". After the fix it passes.
- Live check on the Apollo test host (`scripts/apollo-host/up.sh`), with a 1000 Hz tone played in the VM console session
  by a scheduled task, as T119 describes. A fresh Pairing, then `audio_tone_live 172.17.0.2 27989 <pairing-dir> 1000`
  ten times in a row.
  - Before (main f5e3694, the same ping code as this task's base): only 2 of 10 runs got both audio and video. 6 runs
    failed with 0 Opus packets and 186-187 video events ("no audio packet within 20s"). 2 runs passed on audio with 0
    video events. `audio_tone_live` does not require video, so it counts them as OK.
  - After (this branch): 10 of 10 passed. Each had audio (200-420 Opus packets, 0 lost) and video (14-24 events). The
    first audio packet came 290-310 ms after the start.

## What failed along the way

- The first run after pairing got 403 on `/launch`. The cause was not timing. Apollo named the new Pairing
  "lumen-live-check (2)", because an older "lumen-live-check" existed. `pin.sh`'s `grant_all` matches the exact name,
  so it found the old Client (already with all permissions) and returned without granting the new one. Worked around
  with a scratch script that granted every `lumen-live-check*` Client the permission `119480064` through
  `/api/clients/update`. Filed as B81.

## Not verified

- The lumen app against Apollo was not run live. Its audio socket task (`start_audio` in
  `crates/lumen-app/src/session.rs`) does not use `receive_audio`; it has its own ping loop. The spec review found it
  still pinged at once, so it now waits `AUDIO_PING_DELAY` too. It starts a few milliseconds after the video task (one
  UDP connect between them), so its first audio ping lands about 250 ms after the first video ping. `lumen live-check`
  prints no audio packet count, so a live run would not show whether audio arrived; no test covers the app's ping timing.
- Sunshine hosts were not re-run live. Sunshine keeps a peer per socket, so a delay does not matter to it. The unit
  tests cover the ping timing.

## Left in place

- Apollo keeps the Pairing "lumen-live-check (2)" with every permission.
- The tone task, script and WAV were deleted from the VM. `scripts/apollo-host/down.sh` stopped the VM (`tool.sh` gave
  69).
- The scratch Pairing folder was deleted.
