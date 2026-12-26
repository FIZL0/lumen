# F80: The UI lab's test pattern at the size asked for (2026-12-25)

## Built

- crates/lumen-app/src/lab/pattern.rs: `Pattern::new(width, height, fps)` replaces the fixed 512x288. Sides are rounded
  up to whole 16-pixel macroblocks. The H.264 level is chosen from the size and frame rate (4.2, 5.1, 5.2 or 6.2).
- Frames are much smaller for their size. Before, every macroblock was raw samples (I_PCM). At 1280x800 that would be
  1.5 MB a frame, more than the 4 FEC blocks of 255 packets the Fake Host's packetizer is meant for. Now only the first
  macroblock row of each of the two bands (bars, counter) is raw, and the rows below copy the row above (Intra 16x16
  vertical prediction, no residual). 1280x800 is about 66 KB a frame, 2560x1600 about 139 KB.
- crates/lumen-app/src/lab/host.rs: the Fake Host takes the size and rate from `mode` in launch and resume, then from
  RTSP ANNOUNCE (clientViewportWd, clientViewportHt, maxFPS). ANNOUNCE wins. A slow link still sends at most 15 fps.
- crates/lumen-app/tests/lab.rs: each layout Streams at the size lumen asks for in that layout's window. The Phone
  layout's decoded frames must be 400x864, and the Desktop layout's 1280x800, with bars and counter right from top to
  bottom.

## Decisions

- Round up, not to the nearest, because H.264 encoders do that too. The picture is never smaller than asked.
- No cropping to the exact size, because the task asked for whole macroblocks.
- In the phone window 393 points becomes 392, because lumen itself asks for even sizes.

## Checks

- `cargo test -p lumen-app --test lab`: 6 pass. The unit tests in pattern.rs pass.
- A throwaway program wrote 6 frames each at 392x852, 256x256, 1280x800, 2560x1600, 3840x2160 and 8192x8192.
  ffmpeg with `-xerror -err_detect explode` decoded all of them with no warning, at the right sizes.
- At 1280x800, decoding with `-hwaccel vaapi` requested gave the same MD5 as software decoding.
- phone-frame.png is a decoded 392x852 frame.

## Tried that failed

None.

## Not verified

- The running `lumen --lab` window was not opened and pictured again. The test decodes the same Stream through the
  real session code, but it does not draw it in a window.
