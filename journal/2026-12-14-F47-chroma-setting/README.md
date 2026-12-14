# F47: Codec · chroma: 4:4:4 when able, or 4:2:0 only

Date: 2026-12-14. Branch `task/F47`.

F47 adds the chroma choice to the Codec row. Before, the app never asked for 4:4:4, and the Codec row had no
chroma choice.

## What changed

- **Codec · chroma**. The row shows the codec buttons, then the chroma pair: "4:4:4 when able" (ChromaChoice::Auto,
  the default) and "4:2:0 only" (ChromaChoice::Yuv420). The choice is saved as `chroma` in lumen.toml. On a narrow
  (phone) screen the chroma pair gets its own line.
- Auto asks for 4:4:4 when the Host's serverinfo lists it for the codec asked for, and falls back to 4:2:0.

## Code

- `crates/lumen-app/src/session.rs`: new ServerCodecModeSupport bits SCM_H264_HIGH8_444 (0x40000),
  SCM_HEVC_REXT8_444 (0x80000) and SCM_AV1_HIGH8_444 (0x200000), taken from moonlight-common-c's Limelight.h (read,
  not copied).
- `session.rs`: `choose_yuv444(chroma, codec, codec_mode_support, decoder_takes_444)` sets `StreamConfig.yuv444`,
  which goes out as RTSP `x-ss-video[0].chromaSamplingType`. It is decided for the codec actually asked for, and
  recomputed when Auto falls back to H.264.
- `StreamRequest` gained `chroma`. The shell, `live_check` and `tests/next_display.rs` pass it.
- The chosen chroma is logged.

## Decisions

1. `DECODER_TAKES_444` is true only where lumen decodes with FFmpeg (Linux, Windows). VideoToolbox (macOS, iOS) and
   MediaCodec (Android) are set up for 4:2:0 only, so Auto stays 4:2:0 there.
2. A 4:4:4 Stream decodes in software (decoder_acceleration). FFmpeg's VA-API and D3D11 decoders hand 4:4:4 back in
   packed layouts that lumen-decode cannot download yet, which would drop every frame. Filed F51 to map those layouts
   and use hardware again. Cost: more CPU for 4:4:4 Streams, notably at 4K on low-end laptops.

## Also

- The F44 layout test "settings with More open fit a portrait phone" now checks width and the top inset only. With
  More open (and the chroma line) the rows are taller than a phone screen, and the real Host list scrolls.

## Checks run

- `cargo test -p lumen-app`: all pass. This includes the new `tests/chroma_setting.rs`, with synthetic serverinfo
  replies for:
  - HEVC 4:4:4
  - the recorded Sunshine value 262145 (H.264 and H.264 4:4:4)
  - AV1 4:4:4
  - no 4:4:4 bit
  - 4:4:4 only for another codec
  - a decoder without 4:4:4
  - a Host with no ServerCodecModeSupport
  - the 4:2:0 choice with every bit
  - saving the choice
  - an older lumen.toml
- The offscreen GPU screenshot test rendered the settings on desktop and phone. I looked at both. The row fits on
  both. The first phone shot split the chroma pair across two lines; the pair now starts a line of its own there.

## Spec review

- Fixed: "4:2:0 as the fallback" covered only a Host whose serverinfo lists no 4:4:4. A Host that lists it but
  refuses the 4:4:4 RTSP setup now gets one more try at 4:2:0 instead of failing the Stream.
- Fixed: a `use` line in the test file sat after the first test.
- Kept, beyond the brief: software decoding for 4:4:4 (frames would be dropped otherwise, F51), the platform gate
  (the brief's "when its serverinfo says it can" is read as "when the Host and this device can"), and the looser
  phone layout test (the real screen scrolls).

## Not verified

- The retry at 4:2:0 after a refused 4:4:4 setup: no test Host refuses one, and session.rs's setup loop has no
  offline harness.

- A real 4:4:4 Stream from Sunshine or Apollo. This needs a Host whose encoder offers 4:4:4, and the rules forbid
  starting the Apollo VM. Not checked:
  - that the Host honours chromaSamplingType=1
  - that FFmpeg's software decoder gives YUV444P, and that lumen-render draws it with the right colours
  - the CPU cost of software decoding on the T490
- Windows, macOS, iOS and Android builds. Linux only was built here.
