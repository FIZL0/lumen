# T87: set up agent-runner's app user for lumen (2026-12-21)

Task: set up agent-runner's app user, `[app_user]` in runner.toml, for lumen. First see that `agent-runner settings` lists app_user; if not, block until the next release.

## What was done

- Nothing built. `agent-runner settings` (181 lines) has no app_user. Installed agent-runner is 0.130.0, also its newest release tag; the package has no mention of app_user.
- agent-runner main (262cf9dde) has no app_user code and no task F824. The only trace is open concept task K56 "App user", with an options page committed (0d8711387).
- No `[app_user]` block and no scripts/app-user.sh written: the key names and how the commands are called are not defined yet, so a guess would be redone.
- Blocked with `--until version:0.131.0`, the next release. Not known that 0.131.0 will contain app_user; whoever reopens this checks `agent-runner settings` first and blocks again if it is still absent.

## For the next session

- From scripts/desktop-check.sh, share: the headless sway start (own XDG_RUNTIME_DIR, wayland-1), the Test host start with pairing of a fresh Client identity, and the cleanup.
- vkbd.py runs once per key sequence and its keyboard disappears when it ends, so the window loses keyboard focus. vpointer.py is one long-running process fed through a pipe.
- Start, input, shot and stop as separate commands need the run folder and pids kept between calls; desktop-check.sh cleans up in an EXIT trap instead.

## Not verified

- The whole check (start, type, click, screenshot, stop by the commands alone; nothing on the person's desktop; nothing left running), because nothing was built.
