# B131: on Windows, a second connect right after a failed one works when the Host closes RTSP with 10053

A second connect right after a failed one failed on Windows with error 10053. Now it sends its `/resume` and works.

## Cause

When the Host lets go of the Held session just after ignoring the new `/launch`, it closes the RTSP connection
unread. `closed_unread` in `crates/lumen-app/src/held_session.rs` knew BrokenPipe, ConnectionReset and
UnexpectedEof, but not ConnectionAborted (WSAECONNABORTED, os error 10053), which Windows gives. The connect then
ended with that error instead of one `/resume`.

## What changed

- `crates/lumen-app/src/held_session.rs`: ConnectionAborted is added to `closed_unread`.
- New unit test `every_way_to_say_closed_unread_is_resumed` covers all four kinds.

## Why B124's check missed it

B124 was tested on Linux only, where this close gives other errors. Only Windows gives 10053.

## Checked

- Before the fix, on real Windows: CI run 52396979722 (main eacc0885) failed
  `a_second_try_works_when_the_host_lets_go_at_once` with "os error 10053".
- Before the fix, on Linux: the new unit test failed on main's code, "ConnectionAborted left: None right: Some(Resume)".
- After the fix, on Linux: `cargo test --locked -p lumen-app --lib --test retry_after_failed_connect` passes, all 198
  lib tests and all 4 retry tests.
- Wine 11.23, `x86_64-pc-windows-gnu` with `--no-default-features`: the 5 held_session unit tests pass. 3 of 4 retry
  tests fail with "no H.264 decoder" there, so that says nothing about the race.

## Tried and failed

`git push` of the branch from the session is refused by the git fence. So `done --blocked` pushes it, and CI is
started on it with `gh workflow run ci.yml -R FIZL0/lumen --ref task/B131`.

## Not verified

- The Windows test job of CI on this branch: not run yet, as it needs the pushed branch.
