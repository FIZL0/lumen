# B115: Desktop asked for while Apollo's built-in Virtual Display app runs: a resize kept the old shape with no line

Result: fixed (offline tests only; not seen live).

## Cause

With lumen's Virtual display setting off, `SizeChange::choose` in `crates/lumen-app/src/resolution.rs` got only the running app's id. It could not tell that the running app was Apollo's built-in "Virtual Display" app, which always has a Virtual display. So it gave Resume, and no New shape notice showed.

## Offline test

Before the fix, on main's code (f1116e1f), the new test `desktop_asked_for_while_apollos_virtual_display_app_runs_shows_the_line` in `crates/lumen-app/tests/resize_relaunch.rs` failed. The running app was given by id only, which is all the old signature could take. Failure: "left: Resume, right: KeepApp". Command: `cargo test --locked -p lumen-app --test resize_relaunch`, 6 passed, 1 failed.

After the fix, the same command gives 7 passed. The final test also passes the UUID, in upper and lower case. It checks the text of the line. It expects Resume when another app with another UUID runs.

`crates/lumen-app/tests/stop_app.rs` (the fake Apollo Host) now also checks that a Stream asking for Desktop while another app runs reports the running app's UUID, not Desktop's. `stop_app`: 2 passed. `stream_restart`: 15 passed.

## Fix

- New struct `launch_or_resume::HostApp`, with the app's id and Apollo's UUID.
- The session reads it from a fresh serverinfo (`currentgame`, `currentgameuuid`) before each /launch or /resume. When lumen launched the app itself, it comes from the app list entry.
- `Session::running_app` gives it, and `shell/stream.rs` passes it to `choose`.
- `choose` gives KeepApp when the running app's UUID is the built-in one's and the running app is not the app asked for.
- `crates/lumen-app/src/session.rs` and `launch_or_resume.rs` changed too, although the task's file list did not name them. The UUID is only fresh there. The serverinfo from connect time can be stale.

## Known gap

- Unchanged from B114: a person's own app that is set to use a Virtual display in Apollo still resumes with no line when the setting is off. serverinfo and the app list do not say which apps have that.
- When a /launch is refused because an app started in between, the running app is not known, so there is no line.

## Not verified

The live resize on a real Apollo Host, for this case and for what B114 skipped: the built-in Virtual Display app, with the setting on and off. windows-vm is stopped, and only a task filed with `--needs apollo` may start it. T173 does this check and has a note for this case.
