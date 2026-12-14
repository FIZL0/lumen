# F24 video encryption

Task F24 decrypts encrypted video packets in lumen-proto, so the Client can ask for media encryption again. Before this, lumen-app set `StreamConfig.encrypt_media = false`, because `VideoDepacketizer` dropped encrypted packets. Audio was only encrypted when the Host asked for it, and a Host that requires video encryption gave no picture.

## Research

- The Host seals video in `ref/sunshine/src/stream.cpp` (about lines 1782-1846). FEC parity is computed over the plain packets, and the RTP and FEC fields are filled in first. Then each packet, data and parity alike, is sealed on its own with AES-128-GCM under the Stream key (rikey). There is no AAD.
- Each sealed packet has a 32-byte header in front of the ciphertext:
  - a 12-byte IV, made from a 64-bit little-endian counter with byte 11 set to `'V'`;
  - the frame number as a u32 little-endian, in clear;
  - a 16-byte tag.
- So the Client opens every packet first, and FEC then runs on plain packets unchanged.

## What changed

- `crates/lumen-proto/src/video.rs`:
  - `ENCRYPTED_HEADER_LEN` is added.
  - `VideoDepacketizer::encrypted(config, &key)` is added.
  - `push()` opens each packet before anything else. Packets of a frame that is already finished are dropped by their clear frame number, before decrypting, as moonlight-common-c does. A packet that does not open is dropped with one warning and counts as lost, so FEC can rebuild it.
  - `receive_video_with_key()` is added. `receive_video` keeps its signature and calls it with no key.
- `crates/lumen-app/src/session.rs`: `encrypt_media` is true again. The video key is passed when the setup's encryption has the VIDEO bit.
- `crates/lumen-proto/examples/clipboard_live.rs`: passes the key too. It asked for encryption by default but read video without a key, so it would get no picture from a Host that offers video encryption.

## Checks run

- `crates/lumen-proto/tests/video_encryption.rs`: 5 tests.
  - Sealed packets give the same frames as plain ones, for sizes from 1 byte to 300 kB, shuffled.
  - A lost first data packet in each of 1 and 3 FEC blocks is rebuilt by FEC.
  - Damaged ciphertext or tag counts as lost and is rebuilt.
  - A wrong key, or clear packets, give no picture and then an IDR request.
  - Late packets of a finished frame are ignored.
- `crates/lumen-proto/tests/stream_fec.rs` still passes.

## Not verified

- A live Stream with video encryption against Apollo or Sunshine. Agents never start the windows-vm container. A person can run `scripts/live-check.sh` against their Host.
- Decryption cost per packet on a slow CPU (for example the T490). It was not measured.
