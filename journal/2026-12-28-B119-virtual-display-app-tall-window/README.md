# B119: Apollo's Virtual Display app did not take a tall window's shape with the Virtual display setting off

Result: fixed, seen live on Apollo 0.4.6 (the Apollo test host).

## Bug

Lumen's Virtual display setting was off for the Host, and the app was Apollo's built-in Virtual Display. The window was resized to 960x1080, a tall window. Lumen asked the Host for 1080x960, the wide shape. The picture had black bars above and below.

## Cause

`launch_stream`, `follow_stream` and `toggle_portrait` took their strategy from `Strategy::for_host`, which looks at lumen's setting only. With the setting off that gives `RotateLocally`. Under Follow device, `RotateLocally` keeps a wide picture and swaps the sides of a tall size, so the wrong size was asked for. The fix below proves this.

B114 fixed only `SizeChange::choose`, which decides whether to relaunch. Its check was offline only, so it missed the size that is asked for.

## Before the fix

The live check on main's code (78cbe91b) failed. `before.log` shows `/cancel`, then "setting up the Stream width=1080 height=960", then `/launch`. `before.jpg` shows the black bars.

Offline, the new test `apollos_virtual_display_app_takes_a_tall_windows_shape_with_the_setting_off` in `crates/lumen-app/tests/portrait.rs` failed: left (1080, 960), right (960, 1080). Result: 17 passed, 1 failed. The test ran against a `Strategy::for_app` that only called `for_host`. That is what main's `launch_stream` did. `Strategy::for_app` did not exist on main.

## After the fix

The same live steps (on the fix before the review's change, see Spec review). `after.log` shows `/cancel`, then "setting up the Stream width=960 height=1080", then `/launch`. `after.jpg` fills the window, with no black bars.

In the same run, Desktop with the setting off: `/launch`, then on the resize `/resume` at 1080x960, as before (`desktop-after.jpg`). Its black bars are expected: the VM's own screen stays wide. In the pictures only the left half is lumen's window.

Offline: portrait 18 passed. All lumen-app tests pass.

## Fix

- New `Strategy::for_app` in `crates/lumen-app/src/portrait.rs`. It counts the built-in app as having a Virtual display when it is the app asked for, and it is the app that runs or is about to be launched. The check is `resolution::runs_virtual_display_app`, which `SizeChange::choose` also uses.
- `Streaming` got a `running` field: the app that ran in the last session. At first it comes from the serverinfo at connect time, else from the app asked for. It is needed because `launch_stream` runs after the old session is already gone. `Streaming::running_app` and `Streaming::strategy` (`shell/portrait_mode.rs`) are used in all three places.
- `resolution.rs` and `shell/mod.rs` changed too, though the task's file list did not name them.
- The value sent to the Host as the Virtual display request is still lumen's setting.

## Offline test

The test also expects no change (1080x960) for these cases:

- Desktop.
- Desktop asked for while the built-in app runs.
- The built-in app asked for while another app runs.
- The running app is not known.
- An own app with the same name.
- A Host that says it cannot make a Virtual display.

## Spec review

The review found one gap: before a session has asked the Host, lumen guesses which app will run. If the built-in app
is asked for while another app runs, and that app closes just before the Stream is set up, the Host launches the
built-in app at the wide size. Fixed with `check_running_app` (`shell/portrait_mode.rs`): once the Stream has started,
the session knows the app; when the guess was wrong, the size is picked again, and the Stream is set up again only if
it changed.

The live check with the built-in app was repeated on this final code: 1920x1080, then `/cancel`, 960x1080, `/launch`,
one set-up each, and no black bars.

## Hiccup

The first start of `app-user.sh start apollo` for the after check failed. The live check got 403 Permission denied twice, within 50 ms, before Apollo applied the permissions that `pin.sh` gives. The second start worked. Filed as T179 (`scripts/app-user.sh`, `--needs apollo`, low): `start apollo` should wait for the permissions and retry while the answer is 403.

## Setup

The Apollo test host was stopped with `down.sh`. The Client was unpaired.

## Not verified

- Portrait mode set to Always or Off, and the Portrait Key combo, with the built-in app live (checked from the code only).
- A real phone being turned.
- The built-in app asked for while another app runs, live (offline test only).
- `check_running_app` when the guess is wrong: no test reaches it, as it needs an app to close within that moment. The live check shows only that it does nothing when the guess is right.
