# R66 ping_stagger on macos-latest after B107: passes

Reused CI run 51942376266 (ci.yml, workflow_dispatch on main, commit c44dc6a, which contains B107's a8d5d06). The run succeeded, so no new run was started.

Job `test (macos-latest)` (160595619917): `first_audio_ping_leaves_well_after_first_video_ping ... ok` in `tests/ping_stagger.rs`, the only test in that file. No B task filed.

The leftover remote branch task/B107-ci (9a90bb3, a throwaway cut-down ci.yml and a copy of the old test) is **still on GitHub**. `git push origin --delete task/B107-ci` was refused by the runner's hook: "the git fence: no `git push` here. `run done` pushes your task branch; the runner pushes the merge." I did not try another way around it. It can be deleted by hand from a normal checkout with that same command.

## Not verified

- One macOS run only: it shows the test passing once, not that it can never fail. The assumption that macOS loopback keeps ping and marker in order was not measured separately.
