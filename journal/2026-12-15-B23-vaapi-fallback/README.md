# B23: VA-API fallback is the 4:4:4 Stream, not a broken driver

Date: 2026-12-15. Branch `task/B23`. Re-check of T3 with `scripts/live-check.sh --test-host`.

## What the run showed

- The 2026-12-11 run decoded with VA-API. The 2026-12-15 run logged "hardware pixel format not offered;
  decoding in software". It also had one 0 fps second and two seconds with about 27 dropped frames, 48.7 fps
  on average.
- The cause is not the driver or FFmpeg. The pacman log shows mesa 26.3.1 and ffmpeg 9.1 were both installed
  on 2026-12-04, before the 12-11 run that used VA-API.
- Since F47, Colour Auto asks the Host for 4:4:4 when the Host lists it. Since F51, 4:4:4 Streams use
  `Acceleration::Auto` instead of `Software`. So the Test host's Stream is H.264 4:4:4. An
  `LUMEN_LOG=info` run showed `asking the Host for the video codec=H.264 chroma="4:4:4"`.
- This desktop's GPU (AMD Radeon RX 9070 XT, radeonsi VA-API) has no 4:4:4 decode profile. FFmpeg's
  `get_format` therefore offers no VAAPI format, and the decoder rightly decodes in software. The 12-11 run
  was 4:2:0, which VA-API decodes (`h264_decodes_in_hardware_when_available` passes here).
- Software is the intended behaviour. The README's "Desktop first: prefer 4:4:4 chroma" means sharp text
  over hardware decode. Software decode of the 720p 4:4:4 Stream takes 0.4-0.5 ms per frame.

## Stalls

Not reproduced. Three runs on main and this branch gave 60.0 fps, 60.0 fps (a 4 s run) and 60.0 fps, with 0
dropped frames. At 0.4 ms per frame the software decoder cannot explain a 0 fps second. The most likely cause
is load on the machine from other agents' test gates during the 12-15 run. This is not proven.

## What changed

- `crates/lumen-decode/src/ffmpeg.rs`: `get_format` logs the fallback at debug instead of warn, because it is
  expected and not a fault. The one line in `receive` now names the stream's pixel format, e.g.
  "ffmpeg-vaapi: the device cannot decode this 4:4:4 stream (yuv444p); decoding in software". It is info for a
  4:4:4 stream (few devices decode 4:4:4) and still a warning for any other (4:2:0 falling back means the
  driver or FFmpeg build lost a profile): a spec-review fix, so a real driver regression still shows.
- `crates/lumen-decode/tests/fallback_log.rs` (new): decodes the HEVC 4:4:4 fixture with
  `Acceleration::Auto` under a tracing subscriber that records WARN events. It asserts that no warning is
  logged.

## Checks run

- The new test on main's code, before the fix, FAILED here: `lumen-decode warned: ["hardware pixel format
  not offered; decoding in software"]` (decoded by ffmpeg-software). After the fix it passes.
- Live check on main, before: the WARN line was printed, 60.0 fps average.
- Live check after the fix: no "decoding in software" warning, 609 frames in 10.1 s, 60.0 fps average, exit
  0. This meets the Check (no warning, above 55 fps). Again after the review fix: 610 frames in 10.1 s,
  60.0 fps, 0 dropped in every second, no warning.
- The test uses the HEVC 4:4:4 fixture, while the Test host sends H.264 4:4:4; both take the same fallback
  path (no VAAPI format in `get_format`), and the live check covers H.264.

## Follow-up

- The live check prints "streaming 1280x720 H.264, decoder ffmpeg-vaapi" at the start, before the first
  frame. So it names VA-API even when the decoder falls back to software. Filed as B24 (low) with
  `agent-runner plan add`.
- The 12-15 stalls: filed as R26 (low), to run the live check under load and record them.

## Not verified

- The 0 fps second and the dropped frames of the 12-15 run. They did not happen again in three runs, and the
  cause is not proven.
- Hardware 4:4:4 decode on a GPU that has a 4:4:4 profile (e.g. newer Intel). None is available here.
