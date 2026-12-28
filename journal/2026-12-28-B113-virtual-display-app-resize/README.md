# B113: Apollo's built-in Virtual Display app did not follow a resize

Result: fixed.

## Cause

B110 made a resize relaunch only Desktop on an Apollo Host with the Virtual display. Every other app is kept open, with black bars. Apollo's built-in app "Virtual Display" has no command, so closing it loses nothing, but B110 kept it too, as if it were a person's app.

Apollo gives that app a fixed UUID, 8902CB19-674A-403D-A587-41B092E900BA (ref/apollo/src/process.h:37). process.cpp (about line 1451) adds it with no command. nvhttp.cpp:1127 sends the UUID in the app list, and lumen-proto already parses it into App::uuid.

## Fix

- `is_desktop` in `crates/lumen-app/src/resolution.rs` also accepts that UUID, in either letter case.
- It is recognised by UUID only, not by name. An app of the person's own called "Virtual Display" may run something, so it stays open.

## Offline test

Before the fix, on main's code (17aef9a2), the new test `apollos_virtual_display_app_relaunches_like_desktop` in `crates/lumen-app/tests/resize_relaunch.rs` failed: "left: KeepApp, right: Relaunch". Command: `cargo test --locked -p lumen-app --test resize_relaunch`, 4 passed, 1 failed.

After the fix, the same command gives 5 passed. The test also checks that the built-in app is kept when another app is the one running.

## Not verified

- A live resize with this app on the Apollo test host. This machine can run it, but `windows-vm` was stopped and only a task filed with `--needs apollo` may start it. This one was not, and `agent-runner device take apollo` was refused ("this project uses no device named apollo"). So the VM was not started, and the live check is filed as a task of its own. The relaunch path itself was checked live with Desktop in B110.
