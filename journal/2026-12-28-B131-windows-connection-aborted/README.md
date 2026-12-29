# B131: on Windows, a second connect right after a failed one works when the Host closes RTSP with 10053

A second connect right after a failed one failed on Windows with error 10053. Now it sends its `/resume` and works.

## Cause

When the Host lets go of the Held session just after ignoring the new `/launch`, it closes the RTSP connection
unread. `closed_unread` in `crates/lumen-app/src/held_session.rs` knew BrokenPipe, ConnectionReset and
UnexpectedEof, but not ConnectionAborted (WSAECONNABORTED, os error 10053), which Windows gives.

## What changed

- `crates/lumen-app/src/held_session.rs`: ConnectionAborted added to `closed_unread`.
- New unit test `every_way_to_say_closed_unread_is_resumed` covers all four kinds.

## Why B124's check missed it

B124 was tested on Linux only, where this close gives other errors. Only Windows gives 10053.

## Checked

- Before the fix, on real Windows: CI run 52396979722 (main eacc0885) failed
  `a_second_try_works_when_the_host_lets_go_at_once` with "os error 10053".
- Before the fix, on Linux: the new unit test failed, "ConnectionAborted left: None right: Some(Resume)".
- After the fix, on Linux: `cargo test --locked -p lumen-app --lib --test retry_after_failed_connect` passes.
- Wine 11.23, `--no-default-features`: the 5 held_session unit tests pass. 3 of 4 retry tests fail with "no H.264
  decoder", so that says nothing about the race.
- After the fix, on real Windows: CI run 52410793934 on this branch (d86c5b6f) is green, the Windows test job too, with
  `a_second_try_works_when_the_host_lets_go_at_once` and the new unit test passing. `git push` is refused by the git
  fence, so `done --blocked` pushed the branch for this run.

## Reopened 2026-12-29

- The fix was already on main (merged 2026-12-28); no code changed in this session.
- CI run 52410793934 read again on GitHub: success, on d86c5b6f, with "test (windows-latest)" green.
- On main at 777cb318, on Linux: the 5 held_session unit tests and the 3 a_second_try_* tests in
  retry_after_failed_connect pass.
- The newest CI run on main, 52454314029, is red only in "Window remembered (macos-latest)": that is
  T172's check and bug B116, not this bug. Its test jobs were skipped, so it says nothing about B131.

## Not verified

none
