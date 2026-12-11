# F28: Annex B NAL splitter and parameter-set extraction

Added `crates/lumen-decode/src/annexb.rs` (`pub mod annexb` in lib.rs), shared by the coming MediaCodec and
VideoToolbox backends (docs/mobile.md, step 3):

- `split_nals(au)`: iterator over NAL units with start codes (3- or 4-byte) removed. It skips bytes before
  the first start code and empty units, and drops trailing zero bytes (`trailing_zero_8bits`). Emulation
  prevention bytes stay in place.
- `nal_type(codec, nal)`: header type for H.264 (`& 0x1f`) and HEVC (`(b >> 1) & 0x3f`); `None` for AV1.
- `parameter_sets(codec, au) -> ParameterSets { vps, sps, pps }` (borrowed slices, stream order),
  `is_complete(codec)` and `ordered()` (VPS, SPS, PPS, the order the format description takes).

Tests: `crates/lumen-decode/tests/annexb.rs`, 12 tests on synthetic H.264 and HEVC access units.

Choices: the AVCC length-prefix rewrite for VideoToolbox's `send` was left to that backend's task, since this
task only asked for splitting and parameter sets. The splitter also drops trailing zero bytes of each
unit, which is correct for well-formed streams (units end in rbsp_trailing_bits); the `split_nals` doc comment
says which bytes are dropped.

Tried and failed: the first synthetic HEVC SPS ended in a 0x00 byte, which the splitter trimmed as a trailing
zero. Real NAL units end in rbsp_trailing_bits, so they never end in 0x00. I fixed the fixture, not the code.

**Not verified**: whether the output is accepted by real MediaCodec (Android) and VideoToolbox (iOS/macOS).
Neither backend is written yet, so nothing calls it, and it can only be checked once those backends land.
