# T158a: the link change test passes on real Windows CI, no code change needed

Date: 2026-12-26. Branch `task/T158a`. The rest of T158, after the Control stream fix (B101).

`a_link_change_reconnects_the_stream` in `crates/lumen-app/tests/link_change.rs` passes on `windows-latest`. Had it
failed, the plan was to print the control socket's error and fix it. It did not fail, so nothing was changed in code.

## Before

- Run 51930059703, commit 5ba768e, `windows-latest`: test FAILED, "link_watch notices the link change: got
  Disconnected 3.0027583s after the drop".

## With B101

- Run 51938674256, commit 00ed705 (already started on main when this task began, without B103 and B104): both tests in
  `link_change.rs` ok; the whole `windows-latest` test job succeeded.

## This task's run

- `gh workflow run ci.yml --ref main`, run 51940001159
  (https://github.com/FIZL0/lumen/actions/runs/51940001159), commit 65b1e05: main with B101, B103 and B104. B104 had
  changed `crates/lumen-proto/src/control.rs` after the earlier run, which is why this run was started.
- Both `link_change.rs` tests ok; all five `control::refused_port_tests` ok; the whole `windows-latest` test job
  succeeded.
- The "app run (windows-latest)" job and the macOS .dmg job succeeded too.

## Not verified

- A real network change on a real Windows PC. The test plays the link change with a mock Host on 127.0.0.1 whose
  port closes and opens again.
- The macOS test job of run 51940001159 was still running when this was written. It is not part of this task.

## Found, not fixed

- None. Nothing tried failed.
