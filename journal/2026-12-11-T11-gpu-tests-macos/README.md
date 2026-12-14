# T11 GPU tests on macOS (Metal)

What happened:
- 2026-12-11: `ssh -o ConnectTimeout=10 mba` failed: "ssh: connect to host mbas-macbook-air port 22: Connection timed out".
  `tailscale status` showed mbas-macbook-air as offline. Blocked for a person to wake it.
- 2026-12-14: the person woke the MacBook Air. `ssh mba` worked (Darwin 24.6.0, arm64, Apple M3, rustc 1.99.1).
- Copied the worktree (no `target`, `ref`, `.git`) to `~/lumen-t11` on the Mac with rsync.
- First try: `LUMEN_REQUIRE_GPU=1 cargo test --locked -p lumen-render --test convert -- --test-threads=1`
  failed to build: the dev-dependency `lumen-decode` (for `tests/decoded_frames.rs`) needs FFmpeg, and the Mac
  has none (and `pkg-config` was not on the ssh PATH). I did not install FFmpeg on the person's laptop.
- Second try: in the Mac's scratch copy only, took the `lumen-decode` dev-dependency out of
  `crates/lumen-render/Cargo.toml` and ran the same command without `--locked` (the lock file would change).
  Result: `test result: ok. 9 passed; 0 failed` in 0.46s, with `LUMEN_REQUIRE_GPU=1`, so a real adapter was found
  (on macOS wgpu uses Metal). All of convert.rs passed: every layout, matrix and range, 4:2:0 chroma siting,
  rotation, integer scaling, letterbox, 1:1, sRGB target, wrong-matrix check.
- Removed `~/lumen-t11` from the Mac afterwards. No code changed in the repo.

**Not verified**
- `tests/decoded_frames.rs` on macOS: it needs FFmpeg, which the Mac does not have; installing it
  (`brew install ffmpeg`) is the person's call. It ran on Linux in T7.
- That the adapter was Metal and not something else is inferred (wgpu on macOS has only Metal by default);
  the test does not print the backend.
