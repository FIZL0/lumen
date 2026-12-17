# T74: hosts for the checks that waited on a person (2026-12-17)

Goal: let agents run the checks that waited on a person: F31 (the Android phone group), F25 (a Host with two
displays, next display Key combo) and F47 (a Host that offers 4:4:4).

## What was done

1. The Docker Test host already offers 4:4:4. Its software encoder (libx264) reports ServerCodecModeSupport
   262145 = 0x40001: H.264 and H.264 High 4:4:4 (bit 0x40000). `docs/test-host.md`, "Sunshine's config", now says
   that under the old "Only H.264 is offered" line.
2. New `scripts/test-host/yuv444-live.sh`. It starts its own Test host (container `lumen-test-host-444`, base port
   60989) and opens a white xterm with small coloured text. It saves the Host's screen with xwd as the truth, then
   streams 1920x1080 twice with fresh identities: Chroma Auto (must ask for 4:4:4; decoded by ffmpeg-software,
   since this desktop's VA-API cannot decode 4:4:4) and Chroma 4:2:0 as the control (ffmpeg-vaapi). It compares the
   text window with ImageMagick RMSE. Passes when Auto asked for 4:4:4, the control for 4:2:0, and the 4:4:4 error is
   below 0.6 of the 4:2:0 error. `docs/test-host.md` has a new section "Checking a 4:4:4 Stream".
   Result, two runs: RMSE 4:4:4 0.0148, 4:2:0 0.0714 (about 5x). 30 fps both, latency about 6 to 9 ms.
   By eye, `yuv444-vs-420.png` (top: the Host's screen, middle: 4:4:4, bottom: 4:2:0): 4:4:4 matches the Host,
   and 4:2:0 makes the red and green text darker and smeared.
3. New `scripts/android-tool.sh` and `runner.toml` `[run.tools.android]`: the Android phone as a shared tool.
   Exit 0 when adb sees a real phone (not an emulator) in `device` state, 69 otherwise with the reason on line 1.
   No phone was attached on 2026-12-17 (adb: "no Android phone on adb"). `docs/mobile.md` has a new section
   "The Android phone as a shared tool": how a person attaches a phone, the exit codes, and `wait-for android`.
4. F25 cannot run on the Docker Test host. It needs Foundation-Sunshine's `/displays` list, and Foundation-Sunshine
   ships for Windows only (latest release v2026.1202 has only Windows assets). Upstream Sunshine and Apollo have no
   display list. Follow-up T79 is filed: after T46 (the Windows VM on the T490), give that VM two displays and
   install Foundation-Sunshine.
5. `docs/checks.md`: the 4:4:4 group says agents run it now (T74 passed, numbers above); its T490 part stays open.
   "Agents can run these now" has a line for it. On the runner's list, item 10 (4:4:4) is struck out, and a
   "T74 (2026-12-17)" note explains the move. The Android heading names the `android` shared tool, and the two-displays
   group waits on T79.

## What failed first

The first `yuv444-live.sh` run stopped early, for two reasons, both fixed in the script:

- lumen's chroma line is logged at info level, and the default log level is warn, so the check saw no chroma
  choice. The script now sets `LUMEN_LOG=info`.
- `magick compare` exits 1 when the pictures differ, which is the expected case here. Under `set -e` that ended the
  script before it printed the numbers. The script now reads the RMSE without letting that exit stop it.

## Other Test host on port 57989

A Test host on port 57989 (the default base port) was running, and belonged to another task. This task left it
alone. This task used its own container names and ports, 61989 and 60989, and both were removed when the checks ended.

## Not verified

a. The 4:4:4 picture as drawn in lumen's window. The check compares the decoded frame, converted on the CPU. The
   window's GPU 4:4:4 path is covered by lumen-render's tests `convert.rs` and `decoded_frames.rs`, not by a live
   window run, since opening a window on the person's desktop was not wanted.
b. Software 4:4:4 decode CPU use on the T490. The T490 was offline: `ssh: connect to host omarchy-tp port 22: Connection timed out`.
c. All Android phone checks (the F31 group). No Android phone is attached, and adb lists none. A person must plug one in.
d. F25, two displays. No Foundation-Sunshine Host exists here. Filed as T79.
e. `runner.toml`'s new tool shows in `agent-runner device list` only after the merge, because that command reads the
   main checkout.
