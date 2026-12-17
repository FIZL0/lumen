# T76: FFmpeg decoder in the Windows and macOS cross-checks

T72 cross-checked Windows (x86_64-pc-windows-gnu) and macOS (aarch64-apple-darwin) with
`--no-default-features`, leaving the FFmpeg decoder (`lumen-decode`'s `ffmpeg` feature) and its
`cfg(target_os = "windows")` / `cfg(not(any(linux, windows)))` arms in `crates/lumen-decode/src/ffmpeg.rs`
unchecked, because ffmpeg-sys-next "needs the target's FFmpeg libraries".

## What I found

- `cargo check` links nothing. ffmpeg-sys-next's build script, given `FFMPEG_DIR`, only reads
  `$FFMPEG_DIR/include`: it compiles a feature probe with the *host* compiler and runs bindgen. So the
  target's FFmpeg headers are enough, no libraries.
- FFmpeg's public headers are target-neutral apart from `avconfig.h` (big-endian, fast-unaligned), which
  matches on x86_64 and aarch64. The host's FFmpeg 9.1 headers (pkg-config `includedir`) serve.

## What failed first

- Windows: bindgen emitted `__tile1024i_str` (from clang's `amxintrin.h`), which rustc rejects
  (E0587 packed + align, E0080). Chain: ffmpeg-sys-next's `hwcontext_wrapper.h` includes
  `libavutil/hwcontext_d3d11va.h` / `hwcontext_d3d12va.h` when `<d3d11.h>`/`<d3d12.h>` exist; MinGW has them,
  and they include `rpc.h` -> `windows.h` -> the x86 intrinsics *before* the `__d3d11_h__` guard the wrapper
  defines. Fixed by stub `d3d11.h`, `d3d12.h`, `d3d12sdklayers.h`, `d3d12video.h`, `initguid.h` in the
  FFMPEG_DIR include dir (an `-I` dir, so it wins over MinGW's system dir); the wrapper declares the D3D types
  it needs itself.
- After changing headers, ffmpeg-sys-next's build script does not rerun (it tracks only `FFMPEG_DIR` the
  variable); `cargo clean -p ffmpeg-sys-next --target …` forced it.

## What changed

`scripts/check-targets.sh`: the desktop cross-checks now run with default features. The script builds
`target/check-targets-ffmpeg-<libavcodec version>/include` (named by version so an FFmpeg upgrade changes
`FFMPEG_DIR` and reruns ffmpeg-sys-next's build script; symlinks to the host's libav*/libsw* headers plus the D3D stubs),
exports `FFMPEG_DIR`, and passes the Apple SDK to bindgen for macOS (`BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_darwin`).

## Checked

- `scripts/check-targets.sh` end to end, after `cargo clean -p ffmpeg-sys-next` for both targets: exit 0;
  host, iOS, Android, Windows (gnu) and macOS checks all finish, ffmpeg-sys-next, ffmpeg-next and
  lumen-decode compiled for both desktop targets.
- Without the D3D stubs the Windows check fails (the `__tile1024i_str` errors above), so they are needed.

## Not verified

- Linking or running the FFmpeg decoder on Windows or macOS: that needs the target's FFmpeg libraries and a
  Windows/macOS machine; this is a compile check only.
- Bindings come from the host's FFmpeg headers, not a Windows/macOS FFmpeg build. A target FFmpeg with a
  different version or configure options could differ in what it exposes.
- MSVC target: still not checked (T72's reason: ring needs lib.exe and the Windows SDK).
