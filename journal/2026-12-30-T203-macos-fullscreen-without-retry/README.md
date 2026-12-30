# T203: macOS check on main without the fullscreen retry

Outcome: on this evidence, lumen does not need a retry. The check ran on main after T191 removed the retry, and macOS did not refuse. No code or script changed; only this journal.

## Run

- Command: `gh workflow run ci.yml -R FIZL0/lumen --ref main -f window_remembered_only=true`
- Run: https://github.com/FIZL0/lumen/actions/runs/52687027093, attempt 1, commit da2f1073 (main, holds T191's removal 304c586b).
- It got a macOS machine on the first attempt. Jobs "Window remembered (macos-latest)" and "Window remembered (windows-latest)" are both green.

## Evidence

- macOS job: every check ok, "all passed".
- Sixth run: TextEdit was put in fullscreen and made the front app. `textedit.png` shows it filling the screen. lumen opened fullscreen at 1024x768, the whole screen, closed with exit status 0, and saved fullscreen = true. `run-6-settled.png` shows lumen filling the screen.
- run-6.log, UTC 2026-12-30:
  - windowDidBecomeKey 05:35:49.532
  - lumen asked for fullscreen once at 49.585
  - windowWillEnterFullScreen 49.603
  - windowDidEnterFullScreen 50.417
- windowDidFailToEnterFullScreen: 0 lines in run-6.log and in the logs of the other five runs.
- Run 52684920436, an earlier green run on the same commit, was the ordinary CI run and skipped this check, so it is not counted.

## Not verified

- A refusal that happens now and then is not ruled out. This is the second run in which macOS did not refuse. The first, 52503458960 attempt 3, still had the retry in the code.
- More than one screen.
- A real Mac with its Space animation at normal speed.

## Next

Nothing filed. If the check ever fails with windowDidFailToEnterFullScreen in run-6.log, lumen needs a retry that leaving fullscreen with the green button does not set off (see T191's journal).
