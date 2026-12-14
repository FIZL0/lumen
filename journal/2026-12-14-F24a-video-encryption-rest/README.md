# F24a video encryption, the rest of F24

F24 lets the Client open encrypted video packets in lumen-proto (AES-128-GCM), so lumen-app can ask for media encryption again. Its session ended before it ran `done`, so its journal was never committed. The runner landed F24 as partial in commit 5d5ea29 and filed F24a for the rest.

## What F24a did

- Re-read the landed code against the brief. Nothing was missing:
  - the 32-byte header (12-byte IV, frame number as u32 LE in clear, 16-byte tag);
  - opening happens before FEC;
  - a packet that does not open counts as lost;
  - `encrypt_media = true`;
  - the key is passed only when the setup's encryption has the VIDEO bit.
- Restored F24's journal at `journal/2026-12-14-F24-video-encryption/README.md` from the runner's `leftover/F24` branch.
- Added an ignored test, `opening_cost`, to `crates/lumen-proto/tests/video_encryption.rs`. It times the same 600 frames of 60 kB (32,400 packets, 1360-byte packet size) through a plain and an encrypted depacketizer.

## Result

Run it with:

    cargo test --release -p lumen-proto --test video_encryption -- --ignored --nocapture

On the desktop (AMD Ryzen 7 9800X3D):

- plain: 0.15 µs per packet (7228 MB/s);
- encrypted: 0.86 µs per packet (1291 MB/s);
- opening adds about 0.71 µs per packet.

At 60 fps and 50 Mbit/s (about 4,600 packets a second) that is about 3 ms of CPU per second, well under 1% of one core.

All 6 tests pass: the 5 in the gate, and `opening_cost` run by hand.

Tried: copying the release test binary to the T490 laptop with `agent-runner device copy` to measure there. ssh to omarchy-tp timed out (port 22), so the laptop was offline. Device released.

## Not verified

- Opening cost on the T490 (slow laptop). The laptop was offline. A person or a later run can copy the release test binary there and run `--ignored --nocapture opening_cost`.
- A live Stream with video encryption against Apollo or Sunshine. Agents never start the windows-vm container. A person runs `scripts/live-check.sh` against their Host.
