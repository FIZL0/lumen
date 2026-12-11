# T10: CI on GitHub Actions, including the Android NDK path

Date: 2026-12-11. Branch `task/T10`.

This runs the check that T1 skipped: "ci.yml running on GitHub Actions, incl. the Android NDK path on the runner image".

## What I did

- Read the CI runs on origin's `main` with `gh run list` and `gh run view`:
  - 48782358125, 48781962438, 48781547544 (2026-12-11).
  - Run 48780285439 (before T8 merged) was all green.
- `check (aarch64-linux-android)` passes on all three runs. The NDK from the runner image (`ANDROID_NDK_LATEST_HOME`) is found, and `cargo check --target aarch64-linux-android` succeeds.
- `check (aarch64-apple-ios)`, and the ubuntu and windows `test` jobs, also pass on those runs.

## What changed

- `crates/lumen-render/tests/decoded_frames.rs`, fixing the macOS failure (commit 66220f2):
  - `test (macos-latest)` has failed since T8 merged. The test asserted FFmpeg pads every plane's rows. On the arm64 macOS runner, FFmpeg's I420P10 strides are [160, 80, 80]: rows of an 80-pixel 10-bit frame already fit its alignment. The test panicked with "strides are not padded, so stride handling is not tested".
  - `check_planes` now returns whether every plane is padded instead of asserting it.
  - New `present_and_check` presents the frame as FFmpeg gave it. When it is not padded, it also presents a copy from `with_padded_rows` (each row followed by 32 junk bytes). Stride handling is still tested on every CPU.

## Verification

- Linux x86, radv GPU: both `decoded_frames` tests pass.
- With the padded-copy branch forced on temporarily, both padded copies also render correctly. Reverted afterwards.

## Problems

- Pushing `task/T10` and starting CI by `workflow_dispatch` on it was refused by the runner's git fence (no `git push` from task sessions). CI was not run on this branch.

## Not verified

- The macOS runner `test` job going green with this fix. That can only be seen after the merge pushes `main` and CI runs there, and the runner does the pushing, not the agent. Check with `gh run list --workflow ci.yml --branch main`.
