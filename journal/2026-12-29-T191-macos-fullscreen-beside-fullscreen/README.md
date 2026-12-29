# T191: a lumen left fullscreen, started while another app is fullscreen (macOS)

Outcome so far: a check and a fix are written and on main (a38f8eb6), neither has run on macOS yet; whether macOS really refuses fullscreen there is still not seen.

## Cause

winit 0.30.13, `platform_impl/macos/window_delegate.rs`, `window_did_fail_to_enter_fullscreen`: when macOS refuses, winit asks again every 0.5 s, but only for a window opened with fullscreen in its attributes. For any other window it just clears its fullscreen state. Since B116, lumen opens in its ordinary size and asks for fullscreen later, so it gets no second try.

## Fix

`FullscreenOnceOpen` in crates/lumen-app/src/shell/window_state.rs. After asking, lumen looks at winit's fullscreen state. If it was cleared (refused), lumen asks again after 0.5 s, 10 tries at most. Fullscreen 3 s after the last try counts as settled. Until then the window counts as fullscreen when its Window state is saved. The fullscreen Key combo stops the tries. idle_wait.rs wakes the event loop for it. Windows and Linux never use it.

## Check

scripts/window-remembered-check.sh has a sixth run. Run 5 now ends in fullscreen, TextEdit is put in fullscreen through Accessibility, then lumen opens and must be fullscreen, with the whole screen's size, and saved as fullscreen. The script prints lumen's and winit's fullscreen log lines, so a `windowDidFailToEnterFullScreen` line shows whether macOS refused.

## Decision

The fix went in together with the check, without first seeing it fail. Only the runner can push, and each GitHub run needs a landing. The log lines show both whether macOS refused and whether the retry worked. If no refusal shows, consider removing the retry.

## Tried

- The MacBook Air did not answer (`ssh mba`: connection timed out), again.
- The check on main, run https://github.com/FIZL0/lumen/actions/runs/52503458960, started twice on 2026-12-29 (attempts 1 and 2). Both times the macOS job was cancelled after 15 minutes without starting: "The job was not acquired by Runner of type hosted even after multiple attempts" (GitHub was short of macOS arm64 machines). So these red runs say nothing about lumen. The Windows job of the same run passed.
- Attempt 3 of the same run was queued before this session stopped. Its result is not known.

## Checked here

- The 9 tests in crates/lumen-app/tests/window_state.rs pass (3 new).
- `bash -n` on scripts/window-remembered-check.sh.

## Not verified

- Everything on macOS. The check runs on main: `gh workflow run ci.yml -R FIZL0/lumen --ref main -f window_remembered_only=true`. No macOS result yet.
- A person who leaves fullscreen with the green button in the first 3 s is taken for a refusal and put back in fullscreen (found by the spec review, open). The first run's log shows how soon macOS reports a refusal: shorten `SETTLES` to just above that, or settle on the window's entry into fullscreen.
- More than one screen.

## Next

- Read attempt 3's macOS job log and its artifact `window-remembered-macos-latest`.
- If attempt 3 got no macOS machine either, run `gh run rerun 52503458960 -R FIZL0/lumen --failed`, or start a new run.
- If it ran: look for `windowDidFailToEnterFullScreen` in run 6's lines, and how soon after the request it comes. Then settle the open point about `SETTLES` (under Not verified), or remove the retry if macOS never refuses.
