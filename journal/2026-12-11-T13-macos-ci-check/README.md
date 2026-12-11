# T13 — macOS CI test job green with the T10 fix

Check only, no code change.

- The merged main (`2c1c932 Merge branch 'task/T10'`) was pushed by the runner and CI ran on GitHub Actions:
  run 48783736828, all five jobs success, including `test (macos-latest)`.
- The next main commit (`c8117cf`, run 48783745246) is also all green.
- In the macOS log, `tests/decoded_frames.rs` (lumen-render) ran: `9 passed; 0 failed; 0 ignored`. That is the
  test that failed on macOS before T10.
- The earlier main runs (F17, T12, T11, T9, T8 merges) failed; they predate the T10 fix.

Checked with `gh run list --branch main` and `gh run view <id> --json jobs` / `--log`.

**Not verified**: none.
