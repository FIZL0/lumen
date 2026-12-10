# F7: lumen-decode with an FFmpeg backend

Date: 2026-12-10. Commits `1c952d0` and `01b17ec` in `crates/lumen-decode`.

One `VideoDecoder` trait: an encoded access unit goes in, a CPU or GPU frame comes out,
with its format (size, 4:2:0 or 4:4:4, 8 or 10 bit, colour space, range). The first
backend is FFmpeg. It decodes in software, and on Linux and Windows it can also use
hardware (VA-API and D3D11VA). VideoToolbox and MediaCodec are stubs that compile on their
targets and report Unsupported.

Spec review found no blockers. Fixed: `is_hardware()` and `backend()` report software when
FFmpeg falls back; EAGAIN on send is `DecodeError::Full`; the hardware surface format comes
from the codec, not a guess; `receive()` docs say what `None` means.

Kept as extras: Av1, `Acceleration` (needed to ask for software), `reset()`, `sample()`,
Bt2020, the `ffmpeg` feature, the macOS fallback to FFmpeg, and the extra tests.

## What changed

- `Cargo.toml`: ffmpeg-next 9.1 (codec and format features) behind an `ffmpeg` feature,
  on by default. Declared only for targets other than iOS and Android, so mobile builds
  never run FFmpeg's build script.
- `types.rs`: formats, `EncodedFrame` (Annex B access unit plus pts), `CpuLayout` (I420,
  I420P10, Nv12, P010, I444, I444P10), `CpuFrame`, `RawSurface` (for later zero-copy),
  `HardwareFrame`, `GpuFrame`, `DecodedFrame`.
- `lib.rs`: `VideoDecoder` and `open()`. macOS and iOS try VideoToolbox (a stub, so macOS
  falls back to FFmpeg), Android tries MediaCodec (a stub), everything else uses FFmpeg.
- `ffmpeg.rs`: low-delay flag and slice threads only, since frame threads add latency.
  Hardware creates a device context and a `get_format` callback that picks the hardware
  format, else FFmpeg's default. `download()` copies a hardware frame out. `Auto` falls back
  to software without a device; `Hardware` fails. Software frames keep FFmpeg's stride.
- `videotoolbox.rs`, `mediacodec.rs`: stubs whose `open()` returns Unsupported.
- `tests/fixtures/video/`: `quadrants-444.hevc` (HEVC 4:4:4, 2388 bytes) and
  `quadrants-420.h264` (H.264 4:2:0, 737 bytes), 64x64, one frame each. `make.sh` builds
  them with ffmpeg `geq`: luma 40 left and 200 right, Cb 90 top and 160 bottom, Cr 200
  left and 60 right.

## Tests

- `tests/decode_sample.rs`: HEVC 4:4:4 and H.264 4:2:0 decode in software. It checks size,
  layout, chroma plane size, pts passthrough, and six quadrant values within plus or minus
  2. Junk input gives an error or no frame.
- Hardware H.264 decode skips with a message when no device exists;
  `LUMEN_REQUIRE_HWDEC=1` makes a skip fail. It ran on VA-API (AMD) here and the pixels match.
- Unit tests for `sample()` with P010 and planar strides.
- Problem hit: the first H.264 fixture had Cb 90 everywhere. `geq` uses X and Y per plane,
  and the script compared against a fixed 32. `make.sh` now uses W/2 and H/2.

## Verification

- `cargo test -p lumen-decode` passes, also with `LUMEN_REQUIRE_HWDEC=1`.
- `cargo check` passes for `aarch64-apple-ios` and `aarch64-linux-android` (default
  features), and for `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` with
  `--no-default-features`.
- clippy clean; rustfmt applied.

## Not verified

- The Windows D3D11VA code with FFmpeg enabled. It did not compile here: bindgen on Linux
  headers fails with `__float128` errors. Its only difference from the Linux arm is two enum
  constants. D3D11VA decoding needs Windows.
- macOS with FFmpeg. 10-bit and HEVC 4:4:4 hardware decode (driver-dependent). Real streams.
- CI on Windows and macOS fails to build lumen-decode until T5 lands.

## Follow-ups

- T5: CI installs FFmpeg dev libraries on Windows, macOS and Linux runners, or tests
  lumen-decode without the feature there.
- F15: lumen-render accepts I420 and I420P10, the layouts software decode produces.
