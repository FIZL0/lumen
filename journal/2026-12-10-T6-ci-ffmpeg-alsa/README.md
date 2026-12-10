# T6 CI: FFmpeg and ALSA development libraries on the test runners

Combined with T5 (same file, same work); T6 adds ALSA for lumen-audio's cpal.

## What I did

`.github/workflows/ci.yml`, `test` job, before `cargo test`:

- Linux: `apt-get install` pkg-config, libclang-dev (ffmpeg-sys-next runs bindgen), the libav*-dev
  set and libasound2-dev (cpal/alsa-sys).
- macOS: `brew install pkg-config ffmpeg`.
- Windows: download BtbN's `ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip`, set `FFMPEG_DIR` (the
  ffmpeg-sys-next build script reads it: `include/` and `lib/*.lib`), `LIBCLANG_PATH` to the
  runner's LLVM, and put its `bin/` on PATH so the test executables find the DLLs.

Chose installing the libraries over `--no-default-features`, so CI actually runs the decode sample
tests on every desktop OS. FFmpeg 8.1 because ffmpeg-sys-next 9.1.1 supports up to 9.1 and the
8.1 asset is a release branch, less likely to break than `master`. The iOS/Android check jobs need
nothing: lumen-decode's FFmpeg dependency is excluded on those targets.

## Tried that failed

- `git push` of task/T5 to trigger CI on the branch: the runner's git fence forbids it. CI is run
  after `done` T6 pushes the branch (workflow_dispatch on task/T5), and checked under T5.

## Not verified

- The CI run itself at the time of this commit; it is checked under T5 (see its journal).
