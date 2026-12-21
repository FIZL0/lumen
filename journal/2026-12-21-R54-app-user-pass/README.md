# R54: app user first pass

## What was done

- Ran the app user's first pass on lumen at commit 54f9637, against the Test host, in a headless sway.
- The report is at ~/.local/share/lumen-app-use/app-user.md. It sits outside the repo on purpose.
- No tasks were filed. No code was changed.

## What differed from the plan

- The task brief said runner.toml had no [app_user] block. It does, so that block was used.
- scripts/app-user.sh does not exist at 54f9637. It and scripts/desktop-check/ were taken from fc331c7 into a scratch worktree. The scratch worktree was removed afterwards.
- lumen itself was built unchanged from 54f9637.

## What failed

- Nothing to report about the harness.

## Not verified

- The report's "Could not try" section lists what this pass could not check. That list stays in the report, not here.
- The report was not compared with the earlier by-hand pass. This task was not allowed to open that pass.
