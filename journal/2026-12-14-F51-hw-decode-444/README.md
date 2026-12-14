# F51: hardware decoding of 4:4:4 Streams

Date: 2026-12-14. Branch `task/B18`. F51 was combined with B18 because both change `crates/lumen-app/src/session.rs`.

## What changed

- `crates/lumen-decode/src/packed.rs` (new): `Packed444` names the packed 4:4:4 layouts hardware decoders
  return. `Vuyx` is 8 bit, bytes V U Y A. FFmpeg calls it `vuyx` or `vuya`. VA-API calls it XYUV and D3D11
  calls it AYUV. `Xv30` is 10 bit, one LE word with U in bits 0-9, Y in 10-19 and V in 20-29. FFmpeg calls it
  `xv30le`, and VA-API and D3D11 both call it Y410. `unpack` splits a picture into three planes, I444 or
  I444P10. lumen-render already draws both.
- `crates/lumen-decode/src/ffmpeg.rs`: `cpu_frame` unpacks a packed download. `layout_of` maps packed
  formats to their planar layout. `gpu_format` uses it, so a hardware frame's `FrameFormat` says 4:4:4.
  Formats are matched by FFmpeg's name (`Pixel::descriptor().name()`), not by `Pixel::VUYX`. The enum variants
  are behind ffmpeg-next's `ffmpeg_6_0` cfg, and that cfg is not visible in this crate.
- `crates/lumen-app/src/session.rs`: `decoder_acceleration` returns `Auto` for 4:4:4 too. A device that cannot
  decode 4:4:4 falls back to software by itself, in `get_format`.
- Tests: `crates/lumen-decode/tests/packed_444.rs` checks the name mapping and the unpacking of each
  packed format, with padded rows and a set alpha or padding byte. `decode_sample.rs` gets
  `hevc_444_decodes_with_the_best_decoder`, which runs the session's path (Auto, then `into_cpu`).
  `chroma_setting.rs` now expects Auto for 4:4:4.

## Checks run

- `cargo test -p lumen-decode --test packed_444 --test decode_sample`, `-p lumen-app --test chroma_setting`: pass.
- This machine's GPU has VA-API, but it has no 4:4:4 HEVC decoder. `ffmpeg -hwaccel vaapi` on a 4:4:4 HEVC
  file fails with "Function not implemented". With Auto, lumen logs "Failed setup for format vaapi" and decodes
  in software ("decoded by ffmpeg-software"). The picture is correct.
- `ffmpeg -pix_fmts` confirms the names `vuyx`, `vuya` and `xv30le`.

## Not verified

- A real hardware 4:4:4 download through the unpack path. Doing that needs a GPU that decodes 4:4:4 HEVC:
  Intel Gen11 (Ice Lake) or newer on VA-API, or a D3D11 GPU on Windows. This desktop's GPU cannot. The T490
  (Intel UHD 620, Gen 9.5) cannot either. It also needs a check that the driver really gives back XYUV/Y410
  and not some other layout.
- Windows D3D11: not built here.
- 12-bit `xv36le` (Y412) is not mapped. lumen asks for 8-bit 4:4:4 only. A frame in that layout fails with
  "unsupported pixel format" instead of drawing wrong.
