# B110: resizing the window closed the app running on an Apollo Host

Result: fixed.

## Setup

Apollo test host (Apollo 0.4.6). An extra app, "B110 Notepad" (command `C:\Windows\System32\notepad.exe`), was added through Apollo's web API and deleted afterwards.

lumen was started with `scripts/app-user.sh start apollo`, with the Virtual display on (the default). The app was picked in Host details, then `scripts/app-user.sh window half` took the window from 1920x1080 to 960x1080. Notepad's process id and start time were read over ssh.

## Before the fix

Main's code (3f83646). The check failed. Notepad was pid 8032 (started 20:51:54) before the resize and pid 3176 (started 20:52:12) after it. So the resize closed the app and opened a new one.

`before.jpg` shows the new shape, but with a new Notepad.

Apollo's source agrees: `/cancel` calls `proc.terminate()`, which ends the process group. So `/cancel` does close such an app, and `/launch` opened a new one.

## Cause

Every resize relaunched the app to get a Virtual display of the new shape. The relaunch used `/cancel` and then `/launch`, so the app the person had open was closed and a new one opened.

## Fix

- `SizeChange` in `crates/lumen-app/src/resolution.rs` chooses Resume, Relaunch or KeepApp.
  - On Apollo with the Virtual display, only Desktop relaunches. That includes Apollo's "Desktop (fallback)" entry and the "Permission Denied" placeholder.
  - Any other app is resumed.
- The session now remembers which app the Host really runs (`Session::running_app`). A Stream resumes whatever already runs, so Desktop chosen while another app runs is KeepApp too.
- The line "To get the new shape, close NAME and open it again." shows once a Stream for a few seconds. It says "the app" when the app is not the chosen one. It uses the timing of PortraitNotice.

- Found by the spec review: a resize while the Stream is still being set up went by a guess of what runs, and could still have closed another app. `Session::stop_app` now closes the app only when the session knows it is the Desktop it launched or resumed.

## After the fix

The same check passed. Notepad was pid 8132 (started 20:54:17) before the resize to 960x1080 and after going back to 1920x1080.

`after.jpg` shows black bars above and below the picture, and the line. The line was gone in a shot about 9 s later.

Also checked live:

- Desktop chosen while Notepad was opened from Apollo: pid 2320 before and after. The line says "the app".
- Desktop alone: still relaunched. The result was a 960x1080 desktop with no bars and no line.

## Offline test

`crates/lumen-app/tests/resize_relaunch.rs` has 4 tests. `SizeChange` is new, so for the "before" run the old rule (always relaunch) was put in it. 2 of 4 failed: another app, and an app that ran before the Stream. With the fix all 4 pass.

`crates/lumen-app/tests/stop_app.rs` runs a real session against the UI lab's fake Apollo Host: Desktop is closed when lumen launched it; another app that ran already stays open, also when the resize comes before the session knows what runs.

After that last change the Desktop case was run live once more (it relaunched in the new shape), and the whole workspace suite passed. The Notepad case was not run again: its path did not change.

## What went wrong on the way

The first try at "Desktop chosen, another app runs" tested nothing. `app-user.sh start apollo` pairs with a live check that ends the running app. The app has to be opened after lumen is up.

## Known effect

Apollo's built-in "Virtual Display" app counts as "any other app", as the task says. So it no longer follows a resize. It runs nothing that could be lost, though. B113 is filed for that.

## Not verified

- A real phone being turned. It takes the same path, restart_stream, as a window resize.
- Unsaved text. The text itself was not typed; only that the process stayed the same was checked.

- The resize during setup (`stop_app` before an app is known) was not tried live: the moment is a fraction of a second.
- The "Permission Denied" placeholder on a real Apollo Host. If Apollo reports the real app's id for it, that app is kept (black bars), never closed.

## Test host afterwards

The VM was left running. It already ran when this task began (started 48 s before, not by this task), and a window of another program, openscrap, opened in it and closed again during the checks. So someone else was using it, and `scripts/apollo-host/down.sh` would have stopped it under them. The extra Notepad app was closed and deleted, and the Client `lumen-app-user` was unpaired.
