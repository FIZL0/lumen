# F83 Ask the Host for 4:4:4 HEVC on macOS and iOS

fixed: macOS and iOS ask the Host for 4:4:4 HEVC when the Host lists it, and the iPhone 15 Pro decodes it with
VideoToolbox: coloured text is sharp with full colours. Decode plus copy is 13.3 ms at 2556x1438 (4:2:0: 7.8 ms).
Not checked on a Mac or on older iPhones and iPads.

Follow-ups: B120 (fall back to 4:2:0 when the decoder refuses 4:4:4), F86 (a faster copy of 4:4:4 pictures).

## What changed

`crates/lumen-app/src/session.rs`: DECODER_TAKES_444 was one yes or no per platform. It is now the list of codecs that
the platform's decoder takes in 4:4:4. FFMPEG_TAKES_444 has all three codecs, VIDEOTOOLBOX_TAKES_444 has HEVC only, and
MEDIACODEC_TAKES_444 has none. choose_yuv444 takes that list. H.264 is left out because VideoToolbox refuses it with
OSStatus -8969. AV1 is left out because lumen's AV1 path takes 4:2:0 only.

`tests/chroma_setting.rs` checks each codec against each decoder's list, on any platform.

## Checks

- `chroma_setting` tests: 8 passed.
- `scripts/check-targets.sh` passes.
- The Test host with `hevc_mode = 2`, as in docs/test-host.md.
- lumen live check on Linux: asked for HEVC 4:4:4, 60.0 fps decoded, 0 dropped, decode 1.5 ms average in ffmpeg-software.
- The iOS app builds on Linux and is signed.

## Live check on the iPhone 15 Pro (2026-12-28)

Setup: Test host with a software encoder, `hevc_mode = 2`, `TEST_HOST_RES=2560x1440`, the LAN address.

- `scripts/iphone-check.sh phone` (pairing, Stream, Trackpad mode, typing) passed, but on an app that turned out not to
  have this change: target/ belongs to the slot, and other tasks had replaced the signed app while this task waited for
  the phone. That run asked for 4:2:0, so its Stream became the 4:2:0 control. The app was then rebuilt from this branch
  and installed over it (pairing kept). The full iphone-check was not repeated on it.
- Rebuilt app, log: "asking the Host for the video codec=HEVC chroma=4:4:4", then "VideoToolbox session for Hevc,
  OutputFormat { chroma: Yuv444, ten_bit: false }".
- Stats at Full, 2556x1438 HEVC (videotoolbox), 35.5 Mbps, 4:4:4 vs 4:2:0:

| Stats line | 4:4:4 | 4:2:0 |
| --- | --- | --- |
| decode (first line) | 13.3 ms | 7.8 ms |
| stage decode | 7.6 ms | 6.7 ms |
| stage copy | 5.7 ms | 1.0 ms |
| stage upload | 1.3 ms | 2.2 ms |
| fps | 39 | 53 |
| Host | 36.3 ms | 27.3 ms |
| dropped | 0 | 0 |

- The lower fps came from the Host: only 40 fps were received (libx265 in software).
- Coloured text zoomed on the phone: 4:4:4 is sharp with full colours, 4:2:0 darker and smeared. By eye, not measured.
  Pictures: 420-above-444.png (top 4:2:0, bottom 4:4:4), stats-444.png (Stats on the phone, half size).
- phone-444.sh drives it. Gotcha: rebuild and sign right before the phone step after a wait.
- The control app was another task's build, not this branch with Colour set to 4:2:0 only.
- State put back: phone lock released, Test host and its state folder removed. lumen (this branch's build, paired with
  the removed Test host) stays installed on the phone.

## Not verified

- A Mac: mba does not answer ssh.
- Older iPhones and iPads.
- 60 fps 4:4:4 on the phone (the Host's encoder gave 40 fps).
- Whether VideoToolbox decoded in hardware (the log does not say). Stats does not name the chroma.
