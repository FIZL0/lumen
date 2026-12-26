# F83 Ask the Host for 4:4:4 HEVC on macOS and iOS

## What changed

`crates/lumen-app/src/session.rs`: DECODER_TAKES_444 was one yes or no per platform. It is now the list of codecs that
the platform's decoder takes in 4:4:4. FFMPEG_TAKES_444 has all three codecs, VIDEOTOOLBOX_TAKES_444 has HEVC only, and
MEDIACODEC_TAKES_444 has none. choose_yuv444 takes that list. H.264 is left out because VideoToolbox refuses it with
OSStatus -8969. AV1 is left out because lumen's AV1 path takes 4:2:0 only.

`tests/chroma_setting.rs` checks each codec against each decoder's list, on any platform.

## Checks so far

- `chroma_setting` tests: 8 passed.
- `scripts/check-targets.sh` passes.
- The Test host with `hevc_mode = 2`, as in docs/test-host.md.
- lumen live check on Linux: asked for HEVC 4:4:4, 60.0 fps decoded, 0 dropped, decode 1.5 ms average in ffmpeg-software.
- The iOS app builds on Linux and is signed.

## Live check on the iPhone 15 Pro

Waiting for the phone, held by another task.

## Not verified

- The iPhone live check (pending).
- A Mac: mba does not answer ssh.
