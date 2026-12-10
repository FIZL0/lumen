# F15: lumen-render accepts planar 4:2:0 (I420, I420P10)

Date: 2026-12-10. Branch `task/F15`.

Spec review: found nothing missing or wrong. Extras kept: the new `is_interleaved()` (needed to tell
NV12/P010 from planar 4:2:0), `bytes_per_sample` derived from bit depth (same behaviour), unit tests.

## What changed

- `crates/lumen-render/src/frame.rs`: `PixelLayout` gains two planar 4:2:0 layouts.
  - `I420`: 8-bit, FFmpeg `yuv420p`. A Y plane, then Cb and Cr planes at half width and half height.
  - `I420P10`: the same plane layout with 16-bit little-endian words holding the value in the low 10 bits, FFmpeg `yuv420p10le`.
  - New `is_interleaved()` is true only for NV12 and P010. It now decides the plane count (2 or 3) and the number of components per chroma texel.
  - `is_subsampled()` still means 4:2:0.
  - `bytes_per_sample` derives from the bit depth.
  - Unit tests cover plane sizes and the properties of the new layouts.
- `crates/lumen-render/src/presenter.rs`: the shader's "interleaved chroma" flag now comes from `is_interleaved()` instead of `is_subsampled()`. The shader itself is unchanged. It already reads separate Cb and Cr textures with 4:2:0 bilinear chroma siting when the interleave flag is 0 and the subsample flag is 1. Upload is direct from the decoder's planes, with no repacking.
- `crates/lumen-render/tests/convert.rs`: the layout, matrix and range loop now covers I420 and I420P10. The pattern builder writes Cr to plane 2 for planar layouts.

## Verification

- `LUMEN_REQUIRE_GPU=1 cargo test --locked -p lumen-render`: passes on this machine's AMD GPU (radv Vulkan). The GPU conversion ran and was not skipped. That covers 9 integration tests plus the unit tests.
- `cargo fmt --check`: clean.
- `cargo clippy --all-targets` for `lumen-render`: clean.

## Problems

- Nothing failed.

## Not verified

- Frames from a real FFmpeg software decode were not fed through the presenter. No decoder-to-presenter wiring exists in `lumen-app` yet. The test uses synthetic patterns in the exact `yuv420p` and `yuv420p10le` layouts.
- The Metal and D3D12 GPU backends were not run. This machine is Linux, and the code has no platform cfg.
