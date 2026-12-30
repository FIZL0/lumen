# T191: a lumen left fullscreen opens fullscreen beside a fullscreen app (macOS)

Outcome: on GitHub's macOS, a lumen left fullscreen opens fullscreen while TextEdit is fullscreen. macOS did not refuse, so the retry that T191 added (on main since a38f8eb6, in releases 0.6.2 and 0.6.3) is removed again. The sixth run of the check stays.

## Cause

Why a refusal was suspected: winit 0.30.13, `platform_impl/macos/window_delegate.rs`, `window_did_fail_to_enter_fullscreen`. When macOS refuses, winit asks again every 0.5 s, but only for a window opened with fullscreen in its attributes. For any other window it just clears its fullscreen state. Since B116, lumen opens in its ordinary size and asks for fullscreen later, so it would get no second try.

## Fix

Removed. `actions.rs`, `idle_wait.rs` and `window_state.rs` in crates/lumen-app/src/shell, and crates/lumen-app/tests/window_state.rs, are again exactly as in commit 92472f5e (B116). The script's wait for a retry is gone too. Its log lines still show `windowDidFailToEnterFullScreen` if macOS ever refuses.

## Check

scripts/window-remembered-check.sh has a sixth run. Run 5 now ends in fullscreen, TextEdit is put in fullscreen through Accessibility, then lumen opens and must be fullscreen, with the whole screen's size, and saved as fullscreen. The script prints lumen's and winit's fullscreen log lines.

## Decision

The task said to fix lumen only if the check failed. It did not fail, so the retry goes. The retry also had a fault: a person leaving fullscreen with the green button in the first 3 s was taken for a refusal and put back in fullscreen. That fault goes with it.

## Evidence

Attempt 3 of https://github.com/FIZL0/lumen/actions/runs/52503458960 got a macOS machine on 2026-12-29. Its macOS job is green and all checks passed. `textedit.png` shows TextEdit filling the screen before lumen opened. In run-6.log: windowDidBecomeKey 11:21:23.504; lumen asked once (tries: 1) at 23.568; windowWillEnterFullScreen 23.597; windowDidEnterFullScreen 24.349; no windowDidFailToEnterFullScreen. The window is 1024x768, the whole screen, and saved fullscreen = true.

## Tried

- Attempts 1 and 2 of the same run got no macOS machine. Both macOS jobs were cancelled after 15 minutes without starting ("not acquired by Runner of type hosted"), so they say nothing about lumen.
- `ssh mba` timed out again on 2026-12-30.
- Pushing the branch to run the check on it before the merge is not allowed (git fence), so the check has not run on the code without the retry.

## Not verified

- The check on macOS with the retry removed. The green run asked only once, which is all the code does now. The follow-up task T203 runs it on main after the merge.
- One sample only. A refusal that happens now and then is not ruled out; lumen would then stay in its ordinary window and save fullscreen = false.
- More than one screen.
- A real Mac with its Space animation at normal speed.

## Next

- T203 (filed low, after T191): run the check on main with the retry gone. If macOS refuses there, it brings the retry back, one that a leave-by-green-button does not set off.
