# T184: cargo test passes on macOS

The check V14 skipped now passed: `cargo test --locked --workspace` on macOS gave 1083 passed, 0 failed, 16 ignored. No product code changed in this task.

- Why V14 skipped it: GitHub had no macOS runner in two tries (run 52351617773), and the MacBook Air was offline.
- The run: a full CI run (`ci.yml`), started by hand on main at acf3861a on 2026-12-29 (run 52471223031). The job `test (macos-latest)` (image macos-26-arm64) ran `cargo test --locked --workspace`: 1083 passed, 0 failed, 16 ignored.
- The 4:4:4 decoder tests, run again with output shown: 7 passed, "decoded by videotoolbox", no SKIP line.
- Same run: the tests on windows-latest passed, and the app run on Windows passed.
- The job `macOS .dmg (macos-15)` was cancelled after 15 minutes, so the run as a whole reads as failed. It is not part of this check.
- Why a new run: the 0.5.1 code had already passed on macOS in later runs. Run 52410793934 on d86c5b6f contains the v0.5.1 tag, and run 52438718120 on aa65ae4b also had the .dmg job pass. But main had changed since, including macOS code from B140, so the check was run again on acf3861a.
- The MacBook Air was tried over ssh twice on 2026-12-29, before and after the CI run. Both times the connection timed out. It is not needed for this check.

## Not verified

- The .dmg build at acf3861a: the job was cancelled. It last passed at aa65ae4b.
- lumen's tests on the MacBook Air itself: it was offline.
- The 16 ignored tests: `cargo test` does not run them.
