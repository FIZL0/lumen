# F36 VideoToolbox AV1 decode

Task F36 lets the VideoToolbox decoder take AV1 streams, so an Apple phone or Mac with the hardware can ask a Host for AV1. Before this, AV1 returned `Unsupported` on every Apple device.

## What changed

- `crates/lumen-decode/src/av1c.rs` (new, pure, no cfg):
  - Splits a temporal unit into OBUs.
  - Reads the sequence header OBU (AV1 spec 5.5): profile, level and tier of operating point 0, bit depth, mono, subsampling, chroma position, colour description, range, max frame size and display delay.
  - Writes the `av1C` record (AV1-ISOBMFF 2.3). The sequence header in the record is rewritten with a size field and no extension.
  - `initial_presentation_delay` is always written as 0, as FFmpeg's `ff_isom_write_av1c` does.
- `crates/lumen-decode/src/videotoolbox.rs`:
  - AV1 no longer returns `Unsupported`. `open()` needs `VTIsHardwareDecodeSupported(AV1)` to say yes, even on iOS. VideoToolbox has no software AV1 decoder, so there is no fallback there. H.264 and HEVC on iOS still try its software path.
  - The session is made from a key frame's sequence header with `CMVideoFormatDescriptionCreate`. Its extensions are `SampleDescriptionExtensionAtoms` holding the `av1C`, `BitsPerComponent`, `FullRangeVideo`, and `YCbCrMatrix` (709, 601 or 2020, when given).
  - A new session is made when the sequence header bytes change.
  - Temporal units go to the decoder unchanged, as voidlink does.
  - Output is NV12, or P010 for 10-bit.
  - Non-4:2:0 or 12-bit streams return `Unsupported`.
  - The format-description code was split into `h26x_format` and `av1_format`. `create_session` now takes the format.
- `crates/lumen-decode/tests/av1c.rs` (new): 16 tests.
  - Fixtures are `tests/fixtures/av1_8bit.obu` (320x240, libsvtav1) and `tests/fixtures/av1_10bit.obu` (1920x1080, 10-bit libaom). Each is one key frame, made with a local ffmpeg.
  - The record built from each fixture matches byte for byte the `av1C` box FFmpeg wrote when remuxing it to MP4.
  - Synthetic headers cover a reduced still picture, timing info with a decoder model and display delay (two operating points), profile 2 12-bit 4:4:4, sRGB identity, and monochrome.

## What failed along the way

- The first test run expected BT.709 or BT.2020 primaries and transfer. The encoders wrote only the matrix; ffprobe confirms primaries and transfer are unknown.
- The record first wrote `initial_presentation_delay` from the sequence header's display delay. That differed from FFmpeg's record, which has 0, so it now writes 0.

## Decisions from the spec review

- Temporal delimiter OBUs stay in the samples. AV1-ISOBMFF 2.4 says samples SHOULD NOT hold them, but voidlink passes the host's temporal units unchanged and decodes AV1 that way. If a device rejects them, strip OBU type 2 in `send`.
- Output stays video range even for full-range streams, as on the HEVC path. VideoToolbox converts, and the frame reports `full_range: false`, which matches the buffer.

## Checks run

- `cargo check` and `cargo clippy` for `aarch64-apple-ios` and `aarch64-apple-darwin`, for `lumen-decode` with `--no-default-features`.
- `cargo test -p lumen-decode`.

## Not verified

- An actual AV1 decode through VideoToolbox. That needs an Apple device with A17 Pro, M3 or later. This machine is Linux and cannot run Apple code.
- Whether VideoToolbox accepts the format description. The `CMVideoFormatDescriptionCreate` and `VTDecompressionSessionCreate` statuses are not checked.
- Whether colour-matrix attachments arrive on AV1 pictures.
