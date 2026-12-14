# T27: run lumen-app on macOS (and Windows in CI)

Date: 2026-12-14. Branch `task/T27`.

F10 only ran `cargo check` for Windows and macOS. This task runs the desktop app on a real macOS machine, and adds a CI job that runs it on Windows.
macOS now builds natively and runs: the window opens and its wgpu (Metal) surface is made, but no frame was presented (the Mac's screen was locked, so the surface was occluded) and no Stream ran. Windows has not run yet. Its CI job is written but has not been dispatched.

## What changed

- `.github/workflows/ci.yml` (commit 08dda1b): new `app-run` job on `windows-latest`.
  - It builds lumen-app with FFmpeg, starts `lumen.exe` with `LUMEN_LOG=info`, and waits 30 s.
  - It fails if the app has exited by then.
  - It takes a full-screen screenshot with System.Drawing and uploads `screen.png` and the logs as the artifact `app-run-windows`.
  - A `workflow_dispatch` input, `app_run_only`, skips the test matrix. macOS minutes cost 10 times as much on this private repo, so the dispatch can run just this job.
- Plan: T37 is filed (low, after T27). It dispatches the `app-run` job after the merge and checks the screenshot.

## What I did

macOS, on a MacBook Air (macOS 15.8.3, arm64, Rust 1.99.1 from rustup). The Mac has no FFmpeg, so the build used `--no-default-features`. On macOS, lumen-decode uses VideoToolbox anyway. FFmpeg is only a fallback there.

- Copied the source with `git archive` to a scratch folder on the Mac.
- `cargo build --locked -p lumen-app --no-default-features` built and linked natively in 50 s. This uses the real ring C code and the Apple SDK from the Command Line Tools. It replaces F10's stubbed-ring `cargo check`.
- Ran `lumen` with `HOME` set to a scratch folder. The `lumen.toml` had `discover_lan` and `discover_tailscale` off, so no probe reached the person's Hosts.
  - The app opened its window. A small Swift tool using `CGWindowListCopyWindowInfo` listed a "lumen" window, 1280x828 at (320,82).
  - The process was still alive after 15 s and after 20 s. I stopped it.
  - With `LUMEN_LOG=debug`, the log showed `lumen_app::shell::gpu: surface texture: Occluded`. The wgpu Metal surface was made, but the screen was locked or asleep, so no frame was presented.
- Tried a live Stream from the Mac against a Test host on the desktop.
  - I changed `TEST_HOST_BIND` in `scripts/test-host/up.sh` for one run, so the Test host also listened on the desktop's Tailscale address. I ran `lumen live-check` on the Mac.
  - It failed: "the Host did not answer within 5s". The desktop's firewall only lets the person's real Sunshine ports in from outside. The Test host's 57xxx ports are blocked, and opening them needs sudo with a password.
  - I reverted the `up.sh` change and stopped the Test host with `down.sh`. The person's real Sunshine was not used.
- Windows: no run. The `app-run` job is in `ci.yml`, but it has not been dispatched. Agents cannot push here, and a dispatched workflow runs from a pushed ref.

## Problems

- The Mac went to sleep during the task. ssh timed out twice, for 15 minutes or more each time.
  - I started `caffeinate -dims -t 2400` on the Mac. It ends by itself 40 min after 02:08 local time.
  - The scratch folder on the Mac was deleted.
- `screencapture` from ssh has no Screen Recording permission. It gave only the wallpaper and the menu bar. `screencapture -l <window>` failed with "could not create image from window". So the picture was never seen.
- The Windows runner has no GPU. wgpu must fall back to WARP. lumen asks for `force_fallback_adapter` false, so whether WARP is picked is unknown until T37 runs.

## Not verified

- Windows: the app was never run. T37 covers this.
- macOS: the picture on screen. The screen was locked the whole time, and screen capture was not allowed from ssh.
- macOS: keyboard and mouse input.
- macOS: a Stream with VideoToolbox decode from the app. The firewall blocked the Test host.
- macOS, default features (FFmpeg). CI's macOS test job covers that build.
- Discovery on macOS. It was turned off on purpose.

## Follow-ups

- T37 (low): dispatch `app-run` after the merge, and check the Windows screenshot and logs.
