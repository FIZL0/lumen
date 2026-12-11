# F30: VideoToolbox decoder backend

Task F30 replaces the VideoToolbox stub in `crates/lumen-decode/src/videotoolbox.rs` with a working decoder.
Branch `task/F30`. Builds on F28 (Annex B splitter, docs/mobile.md step 3).

## What was done

- **Session**: `VTDecompressionSession` is created lazily, on the first access unit that carries complete
  parameter sets (SPS/PPS for H.264, VPS/SPS/PPS for HEVC). It is recreated when those sets change.
  The format description comes from `CMVideoFormatDescriptionCreateFrom{H264,HEVC}ParameterSets` with 4-byte
  NAL lengths.
- **Output format**: NV12 (`kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange`). P010 is used for 10-bit when
  the HEVC SPS `general_profile_idc` is Main 10. The session asks for `kCVPixelBufferMetalCompatibilityKey`.
- **send**: rewrites Annex B to length-prefixed NAL units (parameter sets dropped), wraps the result in a
  `CMBlockBuffer` and `CMSampleBuffer`, and decodes it.
- **Output callback**: queues retained `CVPixelBuffer`s. The queue limit is 4; `send` returns `Full` when it
  is reached.
- **receive**: gives `DecodedFrame::Gpu` with a `HardwareFrame` of kind `VideoToolbox`.
- **download**: locks the buffer read-only and copies the Y and CbCr planes tightly packed (`CpuLayout` Nv12 or
  P010).
- **reset**: drops the session. The next key frame creates a new one.
- **RawSurface**: new variant `RawSurface::CvPixelBuffer(*mut c_void)`.
- **open**:
  - `Software` gives `Unsupported`.
  - AV1 gives `Unsupported`, because the decoder needs an `av1C` record from the sequence header. The host
    falls back to HEVC.
  - On macOS without a hardware decoder (`VTIsHardwareDecodeSupported` is false) it gives `Unsupported`, so
    `lumen_decode::open` falls back to FFmpeg.
  - iOS tries anyway.

## Pure helpers

- `crates/lumen-decode/src/avcc.rs` (new, no Apple dependency): `length_prefixed`, `is_parameter_set`,
  `hevc_profile_idc`, `hevc_is_10_bit`, `pack_rows`.
- `crates/lumen-decode/tests/avcc.rs`: 8 offline tests, all pass.

## Dependencies

`objc2-core-foundation`, `objc2-core-media`, `objc2-core-video` and `objc2-video-toolbox` 0.3, for macOS and
iOS only.

## Decisions

- **Synchronous decode.** No `kVTDecodeFrame_EnableAsynchronousDecompression`, which differs from
  docs/mobile.md. `lumen-app` calls `receive` right after `send` and expects the picture then. Async would add
  a frame of latency.
- **Colour space** is read from the CVPixelBuffer's YCbCr matrix attachment (see Spec review). Range is limited,
  because video range is requested.

## Spec review

- **Fixed**: the colour space of each decoded frame is now read from the CVPixelBuffer's YCbCr matrix
  attachment (BT.709, BT.601 or BT.2020; otherwise Unspecified). Before, it was always Unspecified.
  Clippy for `aarch64-apple-ios` is clean after the fix.
- **Fixed**: the doc now says the queue bound (4) is kept by `send`, not by the output callback. So the queue can
  briefly hold more when a replaced session drains into it.
- **Kept on purpose**:
  - Synchronous decode (reason under Decisions).
  - AV1 returns `Unsupported`. A follow-up is filed to build the `av1C` record, so A17 Pro and M3 hardware can
    decode AV1.
  - No `kVTDecodeFrame_EnableTemporalProcessing`. Sunshine and Apollo send low-latency streams without B-frames,
    so decode order is display order.
  - 10-bit is detected only from HEVC `general_profile_idc == 2` (Main 10, what hosts send). RExt 10-bit would
    come out as 8-bit NV12.
  - The pure helpers are in a new cfg-free module, `avcc.rs`, so they are tested offline on Linux. AGENTS.md asks
    for shared logic in plain code without platform cfg.

## Tried and failed

`cargo fmt` also reformatted the F28 `annexb.rs` files. I reverted those changes; only F30 files are kept.

## Checks run

- `cargo check` and `cargo clippy -p lumen-decode --target aarch64-apple-ios`: clean.
- `cargo check -p lumen-decode --no-default-features --target aarch64-apple-darwin`: clean.
- `cargo check -p lumen-app --target aarch64-apple-ios`: clean.
- Workspace gate on Linux: clean.

**Not verified**: any runtime behaviour. That covers session creation, decoding, the output callback and the
download plane copy. Checking it needs a Mac or iPhone with Xcode and the SDK to link and run. This Linux
machine can only `cargo check` the Apple targets, and no Mac device was available to this run.
The macOS build with the default `ffmpeg` feature was not checked; it needs FFmpeg headers for the Apple target.

**Risk**: macOS now picks VideoToolbox before FFmpeg by default. A runtime failure there does not fall back
to FFmpeg.
