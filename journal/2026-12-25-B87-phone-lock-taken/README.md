# B87: lumen went to the background right after Connect, then a black screen (2026-12-25)

Result: Neither lumen nor the rig's 250 ms tap did it. Another project's task cleaned up the phone in the middle of T134's run. Fixed in scripts/iphone-check.sh. The live iPhone checks are still to run.

Status: the fix lands now. The live checks are split off as a part of B87, because the phone was held by another project's task.

## Evidence

From T134's kept target/iphone-check/device.log (local time), and iFizBox's run log:

- 17:50:37 an iFizBox session in its slot 1 (T267) finds the phone busy and runs wait-for iphone15.
- 17:50:50 "slot 1: T267 exited".
- 17:50:51 SpringBoard: Received request to open "com.apple.springboard" from testmanagerd. That is WebDriverAgent's Home. It is not a touch, and not lumen.
- 17:50:52 lumen in the background: Metal "Insufficient Permission (to submit GPU work from background)". Its last log line is at 17:50:52.77, so iOS suspended it.
- 17:50:54 SpringBoard: app switcher on top. T134's 05-stream-start shot is of that. It is before-app-switcher.png in this folder.
- 17:50:59 SpringBoard: SBWorkspaceTerminateApplication for lumen's bundle: "killed from app switcher".
- Then the cleanup presses the side button. T134's shot at 17:51:06 is black.

That lumen was already killed is in the log. That the screen was off is inferred from the cleanup script's last step. So lumen never came back black. It was not running.

This is exactly the order of `tidy` in iFizBox's tools/ui-15.sh: Home, app switcher, swipe every app away, Home, side button.

## Cause

ui-15.sh takes the lock and writes AGENT_SLOT into the lock folder. iFizBox's on_exit hook, tools/ui-release.sh, frees any lock whose slot equals the slot that ended, whoever owns it. It also frees a lock owned by its own task id. Slot numbers are not unique between projects, and task ids repeat between projects too. lumen's slot 1 took the lock, and iFizBox's slot 1 ended. So iFizBox's hook cleaned up the phone and freed lumen's lock.

T134's note, "the phone's lock was free, so no other session should have driven it", missed this. The lock was taken by T134 itself, and given back by the other project.

## Reproduced

Reproduced on main, before the fix. The real iFizBox ui-15.sh and ui-release.sh ran in a private lock folder, with stub curl and ios, so the real phone was not touched.

- The lock was taken as main does it (AGENT_SLOT=1). Then ui-release.sh ran with AGENT_SLOT=1 from the iFizBox checkout. FAILED: the lock was gone.
- The lock was taken with no slot. Then it stayed held by T134.
- The new gate test crates/lumen-app/tests/iphone_lock.rs FAILED on main's script, in both tests. It passes with the fix.

## Fix

scripts/iphone-check.sh:

- phone_lock takes the lock with no AGENT_SLOT.
- The owner is lumen-<IPHONE_ME>, not the bare task id.
- A FAIL says when lumen no longer holds the lock.

docs/iphone.md has this under Gotchas.

No change in crates/lumen-app/src/shell/mobile.rs, the file the task named. The cause is not in lumen's code.

## Why the earlier notes missed it

- B72's check was a Stream frozen on a slow link. That was another cause. Its check watches a Stream in the front. It never had another project's session end during a run.
- B35 was also another cause, a host-side script. It is not this.

## Left for iFizBox

- tools/ui-release.sh should compare the project as well as the slot number.
- Not filed: agent-runner refuses to write another project's plan from a lumen slot. lumen is safe without this. Other projects that take the phone with AGENT_SLOT set are not.

## Live checks on the iPhone 15 Pro

To do: scripts/iphone-check.sh all three times in a row. Home, then launch, with a Stream running, moving again within 5 s. back-check.sh in this folder is written for the second one, and has never been run.

## Not verified

- The live checks above: the phone was busy for this whole session, so nothing of the fix ran on it.
- That a Stream comes back moving after Home. T134's black screen says nothing about it, as lumen was not running.
