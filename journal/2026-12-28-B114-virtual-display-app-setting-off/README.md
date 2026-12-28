# B114: Apollo's built-in Virtual Display app did not follow a resize with lumen's Virtual display setting off

Result: fixed (offline test only; not seen live).

## Cause

`SizeChange::choose` in `crates/lumen-app/src/resolution.rs` looked only at lumen's own Virtual display setting. Apollo's source (ref/apollo) shows more:

- process.cpp:1455-1458 gives the built-in app "Virtual Display" `virtual_display = true`.
- process.cpp:238-241 makes a Virtual display when the Client or the app asks for one.
- nvhttp.cpp:1410 (/resume) sets up the display for the new size only when no Virtual display runs, so it leaves the display alone when `proc.virtual_display` is set.

So with the setting off, a resize gave Resume. Resume keeps the display's old shape, and no line said so.

## Why B110's check missed it

B110's live check, and the tests that expect a relaunch, ran with the Virtual display setting on (the default). They used Desktop and a person's app (Notepad), never the built-in app. One offline test did cover the setting off, but only with Desktop and Notepad, where Resume is right. B113's test for the built-in app also had the setting on.

## Fix

- `choose` counts the built-in app (known by its UUID) as having a Virtual display, whatever the setting.
- It does this only when that app is the one running.
- When another app runs, or the running app is not known, and the setting is off, it stays Resume. Nothing says that app has a Virtual display.
- `shell/stream.rs` needed no change. It already passes the app and the running id.

## Offline test

Before the fix, on main's code (2702dea8), the new test `apollos_virtual_display_app_relaunches_with_the_setting_off_too` in `crates/lumen-app/tests/resize_relaunch.rs` failed: "left: Resume, right: Relaunch". Command: `cargo test --locked -p lumen-app --test resize_relaunch`, 5 passed, 1 failed.

After the fix, the same command gives 6 passed. The test also expects:

- Resume for Desktop with the setting off.
- Resume for the built-in app when another app is the one running.
- Resume for an app of the person's with the same name but no such UUID.

## Known gap

A person's own app that is set to use a Virtual display in Apollo's settings has the same gap with lumen's setting off. It resumes, keeps the old shape, and shows no line. The /applist fields that lumen reads do not say which apps have that setting.

The same when the Stream asks for Desktop (setting off) while the built-in app already runs: `choose` gets only the running app's id, not its UUID, so it resumes and shows no line. Found by the spec review; filed as a follow-up.

Portrait mode still goes by lumen's setting only. With the setting off, the built-in app's picture is turned locally, instead of asking the Host for a tall display.

## Not verified

- A live resize on a real Apollo Host, with the setting on (B113 skipped this too) or off. windows-vm is stopped. Only a task filed with `--needs apollo` may start it. `agent-runner device take apollo` was refused again ("this project uses no device named apollo; it uses: t490"). T173 does this check, and now has a note to do it with the setting off too.
