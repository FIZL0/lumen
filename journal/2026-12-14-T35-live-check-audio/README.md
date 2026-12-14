# T35: live-check --test-host plays sound and counts audio warnings

## What I did

- `scripts/live-check.sh --test-host` no longer passes `--no-audio`. T3 had added it because the audio output flooded
  the log with POLLERR. B7 since made the output reopen itself and rate-limit its log, so the Test host can play sound.
- lumen's stderr is copied with `tee` to a file in the run's temporary config dir, and still shown on the terminal.
- Lines matching `WARN.*lumen_audio` are counted. More than 10 fails the check; otherwise it prints
  `lumen logged N lumen_audio warnings`.
- `docs/test-host.md` updated to match.

## Checks run

- 2026-12-14: `LUMEN_LOG=warn TEST_HOST_NAME=lumen-test-host-t35 TEST_HOST_PORT=61989 scripts/live-check.sh --test-host`
  passed: 610 frames in 10.1 s, 60.0 fps, 0 lumen_audio warnings, 100 input packets decoded by the Host.
- A separate name and port were used because another task's Test host (lumen-test-host on 57989) was running.
- The counting pattern was checked by hand against sample tracing lines, with and without ANSI colours. It matched the
  2 lumen_audio WARN lines, and not INFO or other targets.

## Tried and failed

- Nothing.

## Not verified

- The failure path (10 or more warnings; the spec review pointed out the brief's check wants 0-9 to pass, so the
  bound is `-ge 10`, and the pattern now needs the `lumen_audio::` target) was not triggered against a real stream, because B7's fix keeps the output
  quiet. Only the pattern was checked, on sample lines.
