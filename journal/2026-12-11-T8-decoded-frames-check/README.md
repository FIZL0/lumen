# T8: feed real FFmpeg software-decoded frames through the presenter

Date: 2026-12-11. Branch `task/T8`.

This runs the check that F15 skipped: "Feed real FFmpeg software-decoded frames through the presenter".
F15 added planar 4:2:0 I420 and I420P10 to lumen-render.

## What changed

- No decoder-to-presenter wiring exists in `lumen-app`, so the check is a test instead.
- `crates/lumen-render/tests/decoded_frames.rs` (new):
  - Decodes one-frame streams with lumen-decode's FFmpeg software decoder (`Acceleration::Software`).
  - Uploads the decoder's planes and strides to `Presenter` as they are, with no repacking.
  - Maps the decoder's colour space and range flags to the presenter's matrix and range, as the app will.
  - Renders 1:1 into an RGBA8 target.
  - Checks every pixel is within 3 levels of the source colour, except the 3 px on each side of a block edge and the 2 px at each picture border.
  - Asserts every plane's stride is padded, so the test fails rather than silently stops testing strides if FFmpeg ever stops padding.
- Spec review found the padding was only printed and the edge-margin comment did not match the code; both fixed.
- `crates/lumen-render/Cargo.toml`: lumen-decode added as a dev-dependency, desktop targets only (same cfg lumen-decode uses for FFmpeg).
- `Cargo.lock`: gains that one line.
- `crates/lumen-render/tests/fixtures/` (new), kept inside lumen-render rather than the shared `tests/fixtures/video/`:
  - `blocks-420.h264`: H.264 lossless, decodes to yuv420p, so I420.
  - `blocks-420p10.hevc`: HEVC Main 10 lossless, decodes to yuv420p10le, so I420P10.
  - Both are 80x48 with four solid 40x24 blocks (red, green, blue, (128,64,191)), BT.709 limited range flagged in the stream.
  - `make.sh` regenerates them.
  - Width 80 makes FFmpeg pad rows. Strides came out [128,64,64] for I420 and [256,128,128] for I420P10, so the presenter's stride handling is exercised.

## Verification

- `LUMEN_REQUIRE_GPU=1 cargo test -p lumen-render --test decoded_frames`: both tests pass on this machine's AMD GPU (radv Vulkan), not skipped.
- Negative check: forcing BT.601 instead of the stream's BT.709 makes both tests fail (red came out [233,0,2], off by 22), so the comparison bites. Reverted.
- `cargo fmt --check` and clippy: clean for lumen-render.

## Problems

- Nothing failed.

## Not verified

- The real app path, lumen-app taking frames from the decoder to the presenter on screen. That wiring does not exist yet.
- Hardware decode frames (NV12/P010 from VA-API) through the presenter. That is not this task's check.
- The Metal and D3D12 backends. This machine is Linux.
- GPU-less CI. Without a GPU adapter the tests print SKIP and pass (as `convert.rs` does), so a GPU-less CI would not run this check.
