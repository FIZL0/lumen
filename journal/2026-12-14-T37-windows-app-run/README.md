# T37: run lumen on Windows in CI

Date: 2026-12-14
Branch: task/T37

## Goal

Dispatch the manual CI workflow with only the Windows app-run job:

    gh workflow run ci.yml -R FIZL0/lumen --ref main -f app_run_only=true

Download the `app-run-windows` artifact. Check that `screen.png` shows lumen's Host list window. Check that the app stayed up for 30 seconds.

## What I did

- Confirmed that T27's app-run job is on origin/main (commits 08dda1b and c6bc08f).
- Dispatched run 49245134520: https://github.com/FIZL0/lumen/actions/runs/49245134520

## Result

The job never started. GitHub showed this annotation:

"The job was not started because recent account payments have failed or your spending limit needs to be increased. Please check the 'Billing & plans' section in your settings"

The job ended after 4 seconds. The test jobs were skipped, as intended.

## Tried

- Read the billing state with `gh api /users/FIZL0/settings/billing/usage`. This needs the "user" scope, which the gh token does not have. The call returned HTTP 404.
- Only the account owner can fix billing or raise the Actions spending limit.

## Changes

None to ci.yml. Nothing in the job could be tested.

## Not verified

Nothing the task checks has been verified yet:

- Whether wgpu picks WARP on the GPU-less runner.
- Whether the screenshot step works.
- Whether the Host list window shows.
- Whether lumen stays up for 30 seconds.

Billing blocks every job on the account, so none of these could run.

## Next

Once billing is fixed, reopen T37. Then dispatch the same command again and check the artifact.
