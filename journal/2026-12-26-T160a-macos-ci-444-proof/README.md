# T160a: VideoToolbox decoded the 4:4:4 tests on macOS CI (proven)

Date: 2026-12-26. Branch `task/T160a`. T160 added a CI step that prints which decoder the 4:4:4 tests used. On `macos-latest` it printed "decoded by videotoolbox", and no SKIP appears anywhere in the job log, so the three `ok` results are real decodes. No product or CI change, no bug filed.

## Evidence

- CI run 51944314991 (https://github.com/FIZL0/lumen/actions/runs/51944314991), workflow_dispatch on main at 421cf5d, which has T160. macOS job 160601748416 "test (macos-latest)" succeeded in 6m42s on image macos-26-arm64 20261215.0569.1.
- Step "Show which decoder the 4:4:4 tests used (macOS)" printed "decoded by videotoolbox".
- `hevc_444_decodes_with_the_best_decoder`, `an_8_bit_444_picture_keeps_its_chroma` and `a_10_bit_444_picture_keeps_its_chroma_and_depth` are `ok`. The first is the one that prints the decoder. The other two (`videotoolbox_444.rs`) print none, but assert that the backend is videotoolbox and the picture is Yuv444, so with no SKIP, their `ok` means VideoToolbox decoded them.
- The other jobs in the run (test on Windows, app run on Windows, macOS .dmg) also succeeded. The UI lab job was not asked for and did not run.

## Tried

- GitHub had a Mac free at once, so no rerun was needed.
- `gh api .../jobs/ID/logs` refused to print the log because it has colour codes; it needs `--allow-escape-sequences`.
- Spec review skipped: the diff is only this journal, under 50 lines.

## Not verified

- A Mac other than GitHub's hosted runner, and an iPhone's hardware decoder (F83). This run proves GitHub's hosted Mac only.
