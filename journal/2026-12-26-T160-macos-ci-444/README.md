# T160: the 4:4:4 tests are ok on macOS CI, but not yet proven to have used VideoToolbox (partial)

Date: 2026-12-26. Branch `task/T160`. All three 4:4:4 tests report `ok` on `macos-latest` with B106 on main. The task
also asks that they did not skip, and that log cannot show it: `videotoolbox_444.rs` prints SKIP and still reports
`ok`, and cargo hides what a passing test prints. The CI job now prints it; T160a runs that and reads it.
No bug filed.

## Evidence

- CI run 51942376266 (https://github.com/FIZL0/lumen/actions/runs/51942376266), main at c44dc6a, which has B105, B106
  and B107. Pointed out by the person running this run, and reused.
- Every job that ran succeeded. In the macOS log, `ok`: `hevc_444_decodes_with_the_best_decoder`,
  `an_8_bit_444_picture_keeps_its_chroma`, `a_10_bit_444_picture_keeps_its_chroma_and_depth`. Also
  `desktop_layout_pairs_connects_and_streams_fake_hosts` (B105) and
  `first_audio_ping_leaves_well_after_first_video_ping` (B107), which covers the folded T159.

## A skip is unlikely, not ruled out

The tests skip only when `VideoToolboxDecoder::open` fails, which for HEVC on macOS happens only when
`VTIsHardwareDecodeSupported` says no. On the same runner image (macos-26-arm64, 20261215.0569.1), runs 51935891567
and 51940001159, both before B106, printed "decoded by videotoolbox" (a failing test's output is shown) and failed
with left Yuv420, right Yuv444. Other machines, though, so not proof for this run.

## Changed

- `.github/workflows/ci.yml`: the macOS test job runs `decode_sample` and `videotoolbox_444` once more with
  `--nocapture`, also after a failed test step. The command was run on Linux (prints "decoded by ffmpeg-software";
  `videotoolbox_444` is empty there) and the file parses as YAML.

## Tried

- Own run 51942103637 on main 1b42ff2: GitHub had no macOS machine for 15 minutes ("The job was not acquired by Runner
  of type hosted even after multiple attempts"), as in run 51938674256. The job was re-run, then cancelled while queued
  once run 51942376266 was known. It shows as failed or cancelled for that reason, not for a test.
- Running the new step from this branch: CI needs the branch on GitHub, and sessions may not push. Hence T160a.

## Not verified

- That VideoToolbox decoded in run 51942376266, and the new CI step on macOS: T160a.
- A real Mac's or iPhone's hardware decoder. F83 covers the iPhone.
