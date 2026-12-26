# T149: check the GPU adapter line on Windows

Branch: task/T149

- Why: T146 added an info line naming the GPU adapter, but it could not be checked on Windows with
  WARP. T149 is that check.
- Outcome: it works. No code changed.
- Dispatched with `gh workflow run ci.yml -R FIZL0/lumen --ref main -f app_run_only=true` on main at
  aefe48c, which contains T146's commit 112ab53.

## Checks

- Run 51886275401 (https://github.com/FIZL0/lumen/actions/runs/51886275401): green. app-run took 2m45s;
  the other jobs were skipped as intended.
- With LUMEN_LOG=info, stderr.log in the app-run-windows artifact holds exactly one line:
  `2026-12-26T02:50:58.286638Z  INFO lumen_app::shell::gpu: GPU adapter: Microsoft Basic Render Driver (Dx12, Cpu)`
  stdout.log is empty.
- Microsoft Basic Render Driver is the name WARP, Windows' software renderer, reports. The device type
  Cpu agrees. So this settles what T37's journal could only infer.
- The screenshot shows the lumen window drawn with the Host list, so the surface came up on that adapter.
  The picture is not kept in the repo.
- An earlier CI run on main (51884164650) started before this one but had only the macOS .dmg job, so it
  could not answer the question.

## Not verified

- The line on Windows with a real GPU. The CI runner has none, and that was outside this task's check.
