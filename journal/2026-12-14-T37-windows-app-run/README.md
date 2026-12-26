# T37: run lumen on Windows in CI

Branch: task/T37

## Outcome

The Windows app-run job passed. Dispatched on 2026-12-26 UTC with
`gh workflow run ci.yml -R FIZL0/lumen --ref main -f app_run_only=true` on main at d6adf53.
Run 51882188601, https://github.com/FIZL0/lumen/actions/runs/51882188601: green. The app-run job took
5m52s, and the other jobs were skipped as intended.

- lumen was still running after 30 s. The step throws otherwise, and the artifact has no exit.txt.
- screen.png (beside this README) shows the lumen window on the Host list: My computers "None yet",
  Found nearby "No computers found nearby", Look again, Add by address. The screenshot step worked.
- The CI screen is 1024x768 and lumen opens at 1280x800, so the right and bottom of the window are off
  the screen in the picture.
- stdout.log and stderr.log are both empty at LUMEN_LOG=info. No warnings or errors were logged. lumen's
  info lines cover Streams and Host actions, and none appear at plain startup, so an empty log is expected.
- A console window opens beside lumen. That is already filed as B90.
- ci.yml was not changed: neither the job nor the screenshot step needed a fix.

## Not verified

- Which adapter wgpu picked. WARP is inferred only from the runner having no GPU. lumen never logs the
  adapter (crates/lumen-app/src/shell/gpu.rs, Gpu::new).
- The part of the window that is off the screen.
- A real GPU on Windows.
- Nothing was clicked.

## Follow-up

T146 (low): one info line in Gpu::new naming the graphics adapter, its backend and device type, so the
app-run log shows whether WARP came up.

## History

### 2026-12-14: first try, blocked by billing

Dispatched run 49245134520 (https://github.com/FIZL0/lumen/actions/runs/49245134520). The job never
started: GitHub reported failed account payments or a spending limit, and the job ended after 4 s. The
billing block covered every job on the account. The gh token lacks the "user" scope needed to read billing
(the call returned HTTP 404), and only the account owner can fix it.

A later dispatch on 2026-12-18 (run 50224011641) also failed after 5 s. Its cause was not looked at in
this task, though T140's journal attributes it to billing.
