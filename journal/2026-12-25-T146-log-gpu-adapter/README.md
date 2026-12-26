# T146: log the GPU adapter at startup

Branch: task/T146

- Why: the Windows app-run job in .github/workflows/ci.yml says its log shows whether the wgpu surface
  (WARP, the runner has no GPU) came up. T37's run (journal/2026-12-14-T37-windows-app-run) had an empty
  log at LUMEN_LOG=info, so the log did not show it.
- What: `Gpu::new` in crates/lumen-app/src/shell/gpu.rs now logs one info line right after the adapter is
  chosen: `GPU adapter: <name> (<backend>, <device type>)`.
- The line is logged before the device is requested, so it is there even if that step fails.
- The default level (warn) stays quiet.
- The UI lab's Lab window makes its own Gpu, so `lumen --lab` logs one line per window.
- No unit test: Gpu::new needs a window and a GPU, and the gate is offline and headless.

## Checks

- Debug lumen run for 8 s in a headless sway of its own (own XDG_RUNTIME_DIR and a temporary HOME) on
  this desktop.
- LUMEN_LOG=info printed exactly one line:
  `INFO lumen_app::shell::gpu: GPU adapter: AMD Radeon RX 9070 XT (RADV GFX1201) (Vulkan, DiscreteGpu)`.
- LUMEN_LOG=warn printed no such line.
- First try failed: sway ran with WLR_RENDERER=pixman (as scripts/key-repeat-check.sh does), and lumen
  found no adapter ("vulkan not compatible with provided surface"). Without that setting, sway uses the
  GPU and it works.

## Not verified

- The line on Windows with WARP. The app-run job is manual on GitHub and was not started for this. The
  next app-run shows the line in its log.
