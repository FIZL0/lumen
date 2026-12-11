# T26: Apollo's clipboard during a Stream with video and audio decoded

Date: 2026-12-11. Branch `task/T26`.

T26 runs the check T24 skipped: the clipboard during a Stream with video and audio decoded. T24 ran only the
control stream. The Host is Apollo 0.4.6 in the `windows-vm` container (see `docs/test-host.md`).

## What changed

- `crates/lumen-proto/examples/clipboard_live.rs`: after the control stream connects, the check now receives video
  (`receive_video`) and audio (`receive_audio`, decrypted with the launch key when audio encryption is on) and decodes
  them. Video is H.264, decoded by lumen-decode's FFmpeg software decoder on its own thread. Audio is Opus stereo 5 ms,
  decoded by lumen-audio's `OpusDecoder`. A lost video frame resets the decoder and asks the Host for an IDR frame
  through the control stream. The control stream is told when video is seen.
  - Before the clipboard steps, it waits for 10 pictures (one IDR) and 100 Opus packets (30 s limit).
  - After the clipboard get, it requires more pictures and more Opus packets within 2 s.
- `crates/lumen-proto/Cargo.toml`: lumen-decode and lumen-audio as dev-dependencies (Cargo.lock gains two lines).
- `docs/test-host.md`: the clipboard steps, and the VB-CABLE setup and cleanup.
- `src/` was not changed. Nothing to fix was found.

## Setup

- Apollo 0.4.6 was reinstalled silently in the `windows-vm` container. T25 had just used and removed it. The VM is
  shared with no lock, so T26 waited for T25's session to end first.
- A scratch web login was used. Pairing was done with `/api/login` and `/api/pin`, accepted on try 7.
- The Host is at the container bridge address 172.17.0.2, with the stock ports.

## Problem

- The first run failed. Video was fine (280 pictures, 1280x720, 1 IDR, 0 errors), but there were 0 audio packets in 30 s.
- Apollo's log said "Couldn't get default audio endpoint [0x80070490]" and "Unable to initialize audio capture. The
  stream will not have audio." The VM has no sound device.
- Fix: the VB-CABLE virtual audio driver, as in `docs/test-host.md`, then Apollo was restarted.

## Result

Runs 2 and 3, both with the saved Pairing, both exited 0:

- Encryption 0x5 (control and audio), packet size 1392, decoder ffmpeg-software.
- Run 2: after 1.0 s, 12 pictures (1280x720), 1 IDR and 158 Opus packets. Set wrote 39 bytes, and get read back the
  same 40 bytes (CRLF). In the 2 s after, 18 more pictures and 402 more Opus packets. Totals: 35 pictures, 0 video
  errors, 664 Opus packets, 0 lost. rtt 1 ms. `/cancel` was answered on the first try. Get after cancel was refused (403).
- Run 3: 12 pictures and 186 Opus packets before. 19 more pictures and 398 more Opus packets after. Totals: 692 Opus
  packets, 0 lost, 0 video errors. No Opus decode error was printed in either run.
- Only about 10 pictures a second. The desktop is still, so the Host sends few frames.

## Cleanup

- VB-CABLE was uninstalled (`-u -h`). Its TrustedPublisher certificate was deleted, its endpoint devices were removed,
  and `C:\Program Files\VB` was deleted.
- Apollo: `Uninstall.exe /S` was run. The SudoMaker device ROOT\DISPLAY\0000 was removed and its driver oem17.inf
  deleted. `C:\Program Files\Apollo` and the installer were deleted. The uninstall registry key was confirmed absent.
- The local scratch Pairing, login and cookie jar were deleted.
- The VM was stopped, as it was when found.

## Not verified

1. That the decoded audio carried real sound. No sound was played in the VM. The "not silent" counts (136 of 158 and
   179 of 186 packets above -60 dBFS) are unexplained and were not looked into.
2. The decoded pictures were not looked at or shown on screen. The example has no presenter wiring.
3. Hardware decode (VA-API). Software decode only.
4. Host-side clipboard content. It was not re-read with `Get-Clipboard` this time (T24 did).
5. Real Hosts and Tailscale. The rules forbid them.
6. Encrypted video. The Host did not turn on video encryption (0x5).
7. The spec review's fixes, made after the live runs, were built and linted but not run live: an Opus error count
   in the printed line, a limit of 16 sends to a full video decoder (it looped without a limit before), and
   disconnecting the control stream when video or audio setup fails. Running again would have meant reinstalling
   Apollo and VB-CABLE in the VM for changes that do not touch the passing path.
