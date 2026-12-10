# F8: wgpu YUV presenter

Date: 2026-12-10. Commits `ce760ee` and `12eb8df` in `crates/lumen-render`.

The presenter converts YUV frames to RGB in a shader. It draws into a caller's
`TextureView`; the window and surface stay with lumen-app, so the crate has no winit and
no surface error handling.

Spec review found these gaps, now fixed: rotation was manual only (added `auto_rotate`);
a skip message was hidden and a device failure panicked (now SKIP, or fail with
`LUMEN_REQUIRE_GPU=1`); only centre pixels were checked, so siting was untested (added a
siting test); Half and Ccw90 were not rendered (added); an unused colour field (removed);
a shared uniform buffer was overwritten when two renders were recorded before one submit
(now one buffer per draw).

Kept as extras: sRGB target handling (sRGB surfaces are a common default, and without it
colours are wrong); Half rotation (completes the set); the wrong-matrix guard test.

## What changed

- `Cargo.toml`: wgpu 30 and bytemuck. pollster is a dev-dependency.
- `color.rs`: `ColorMatrix` (Bt601, Bt709), `ColorRange` (Limited, Full), and
  `ConversionMatrix`, one affine 3x4 matrix from integer codes to R'G'B', for 8 or 10 bit.
  Full-range chroma uses (code - 2^(n-1)) / (2^n - 1), as in H.273. `yuv_to_rgb` is the
  CPU reference.
- `frame.rs`: `PixelLayout` Nv12, P010 (value in the high 10 bits), Yuv444 (8-bit planar),
  Yuv444P10 (value in the low 10 bits, like FFmpeg yuv444p10le). `YuvFrame` has planes,
  strides and `validate()`.
- `placement.rs`: `ScalingMode` (Linear default, Nearest, Integer) and `Rotation` (None,
  Cw90, Half, Ccw90). `Rotation::to_fit` picks a quarter turn when orientations differ.
  `Placement::compute`: an exact size match is 1:1 nearest in any mode; Integer uses the
  largest whole factor (smoothed when that exceeds the window); otherwise aspect-fit,
  centred, with black bars.
- `presenter.rs` and `shader.wgsl`, two passes:
  1. Integer plane textures (R8Uint, Rg8Uint, R16Uint, Rg16Uint, read with `textureLoad`, so
     no 16-bit norm feature) become an Rgba16Float picture at stream size. 4:2:0 chroma is
     bilinear-interpolated with left, vertically centred siting: chroma (i, j) sits at luma
     (2i, 2j + 0.5).
  2. The picture is drawn into the target view inside the placement viewport, rotated, with a
     nearest or linear sampler. The rest is cleared to black. For an sRGB target the shader
     decodes to linear first, so values are not encoded twice.
- `GLOSSARY.md`: adds "Scaling mode".

## Tests

- Unit tests: colour math (known BT.601 and BT.709 red, black and white at 8 and 10 bit),
  placement (letterbox, pillarbox, integer, rotation, `to_fit`), frame validation.
- `tests/convert.rs`, 9 GPU tests: all 4 layouts x 2 matrices x 2 ranges against an
  independent RGB-to-YUV encoder (tolerance 3/255); a wrong matrix is detectably wrong;
  letterbox bars are black; 1:1 keeps sharp edges; integer scaling doubles without
  blending; every rotation, including auto; sRGB target; 4:2:0 siting (nearest chroma
  would fail).
- With no adapter or device, each GPU test prints SKIP and passes. With
  `LUMEN_REQUIRE_GPU=1` it fails instead.

## Verification

- `cargo test -p lumen-render` passes on an AMD Radeon with Vulkan (radv), also with
  `LUMEN_REQUIRE_GPU=1`.
- Mutation check: nearest chroma makes the siting test fail.
- `cargo check` passes for `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`,
  `aarch64-apple-ios` and `aarch64-linux-android`.
- clippy clean; rustfmt applied.

## Not verified

- Presenting to a real window surface (no window code yet; lumen-app is a later task).
- GPU tests on Windows, macOS, mobile, or CI runners without a GPU (they would skip).
- Real decoded frames from a host (no decoder hooked up yet).
- Performance at 4K.
