# T43 decoded_frames.rs GPU test on macOS

What happened (2026-12-14):
- `ssh mba` worked (MacBook Air, Apple M3, Darwin 24.6.0). Homebrew is there (`/opt/homebrew`, not on the ssh
  PATH) with `pkg-config` and `nasm`, but no FFmpeg.
- Rather than `brew install ffmpeg` (which would leave FFmpeg and its dependencies on the person's laptop), I
  built a minimal FFmpeg 9.1 (the same version as this desktop, libavcodec 63.24.100) from the release tarball
  into a scratch folder `~/lumen-t43/prefix` on the Mac: shared libraries only, no programs, only the h264 and
  hevc decoders, parsers and demuxers plus the file protocol. Build took a few minutes.
- Copied the worktree there (no `target`, `ref`, `.git`) and ran, with that FFmpeg on `PKG_CONFIG_PATH`:
  `LUMEN_REQUIRE_GPU=1 cargo test --locked -p lumen-render --test decoded_frames --test convert -- --test-threads=1`
- Result: decoded_frames.rs `2 passed; 0 failed` (h264 → I420, HEVC Main10 → I420P10), convert.rs
  `9 passed; 0 failed`. `--locked` built unchanged, no warnings. `otool -L` showed the test binary links
  Metal.framework and the scratch `libavcodec.63.dylib`, so this was a real Metal adapter and the scratch FFmpeg.
- Deleted `~/lumen-t43` from the Mac afterwards; nothing else on the laptop changed. No code changed in the repo.

**Not verified**
- none for this check. The VideoToolbox decode path is not part of decoded_frames.rs and was not run here.
