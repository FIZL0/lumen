# T80: the 4:4:4 picture in lumen's window (2026-12-17)

Goal: the check that T74 skipped. T74's `yuv444-live.sh` compares only the CPU-converted decoded frame. This task
checks the picture as lumen's window draws it, through the GPU presenter (lumen-render), which before was covered
only by lumen-render's tests.

## What was done

1. New `scripts/test-host/yuv444-window-live.sh`. It starts a headless sway at 1920x1080 in a runtime folder of its
   own, so nothing opens on the person's screen, and its own Test host (container `lumen-test-host-444w`, base port
   58989). It opens the same white xterm with coloured text, and saves the Host's screen with xwd as the truth. It
   pairs two fresh identities, Chroma Auto (must ask for 4:4:4) and Chroma 4:2:0 as the control, both with a fixed
   1920x1080 Stream. For each, it runs `lumen connect`, takes a grim screenshot of sway's output after 8 s, and
   compares the text window with the truth (RMSE, ImageMagick). It passes when Auto asked for 4:4:4, the control for
   4:2:0, and the 4:4:4 error is below 0.6 of the 4:2:0 error.
2. `docs/test-host.md`: new section "Checking a 4:4:4 picture in lumen's window". The sentence that said the window's
   GPU path was not covered now points to it.
3. `docs/checks.md`: the 4:4:4 group notes that T80 also checked the picture in lumen's window.

## Result, first run

RMSE 4:4:4 0.0147, 4:2:0 0.0842, so the 4:4:4 error is about 6 times lower. The Auto window logged
`ffmpeg-vaapi: the device cannot decode this 4:4:4 stream (yuvj444p); decoding in software`. The software frames
reach the presenter as full-size Yuv444 planes, so the window shows the GPU's YUV 4:4:4 to RGB conversion. By eye, the
4:4:4 window matches the Host's screen, and 4:2:0 makes the red and green text darker and smeared
(`yuv444-window-compare.png` in this folder: top the Host's screen, middle the 4:4:4 window, bottom the 4:2:0 window).

The script itself does not check the presenter's pixel layout (spec review). Evidence that the window got full
4:4:4 planes, not a 4:2:0 reduction: the window's error (0.0147) equals the CPU-converted decoded frame's in T74
(0.0148), far from 4:2:0's (0.07-0.08), and `crates/lumen-app/src/shell/gpu.rs` maps the decoder's I444 layout to
lumen-render's `PixelLayout::Yuv444`. A blank or late first frame would fail the check (large error), not pass it.

Second run: passed again, RMSE 4:4:4 0.0147, 4:2:0 0.0842 (the same to three figures).

## What failed

Nothing failed in the attempts.

## Not verified

- The person's Hyprland. The sway here is headless, on this desktop's AMD GPU (radv). Other GPUs are not covered
  either: the Intel iGPU on the T490, the Mac, and Windows.
- Hardware 4:4:4 decode into the window. This desktop has no 4:4:4 hardware decoder, so the Auto run was decoded in
  software. Tracked in `docs/checks.md`, the 4:4:4 group (F51).
- CPU use of software 4:4:4 decoding on the T490 (T48).
