# T5 CI: FFmpeg on the test runners — the check on a pushed branch

The ci.yml change itself landed as T6 (same file, same work, plus ALSA); see
`journal/2026-12-10-T6-ci-ffmpeg-alsa/`. This task ran the check.

## What I did

- `done T6` pushed task/T5; started CI on it with `gh workflow run ci.yml --ref task/T5`
  (run 48619243968).
- test (ubuntu-latest), test (windows-latest), test (macos-latest), check (aarch64-linux-android):
  passed on the first attempt. On Windows the log shows `tests\decode_sample.rs` running 4 tests,
  all passing, so the FFmpeg backend is really built and tested there, not skipped.
- check (aarch64-apple-ios) was cancelled after 15 min: "The job was not acquired by Runner of
  type hosted even after multiple attempts" (GitHub macOS arm64 capacity), not a build failure.
  `gh run rerun --failed`: it passed in 21s. All five jobs then green.

## Not verified

none
