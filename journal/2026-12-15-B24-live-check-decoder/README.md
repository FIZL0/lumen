# B24: Live check names the decoder that decoded

Date 2026-12-15, branch `task/B24`. Follow-up to B23.

## Bug

The live check printed `streaming 1280x720 H.264, decoder ffmpeg-vaapi` from `SessionEvent::Started`, which
names the decoder before the first frame. On this desktop's GPU, VA-API cannot decode 4:4:4, so FFmpeg falls
back to software in `get_format` on the first frame of the Test host's 4:4:4 Stream. The frames were decoded
by ffmpeg-software while the check said ffmpeg-vaapi.

Reproduced on main at 324d1b8 with `LUMEN_LOG=debug scripts/live-check.sh --test-host`:

```
streaming 1280x720 H.264, decoder ffmpeg-vaapi
INFO lumen_decode::ffmpeg: ffmpeg-vaapi: the device cannot decode this 4:4:4 stream (yuvj444p); decoding in software
live-check OK: 604 frames decoded in 10.0 s: 60.0 fps average, latency ~5 ms average
```

No line named ffmpeg-software, so the check failed the way B23 reported.

## What I changed

- `crates/lumen-app/src/session.rs`: `SessionSink` gets a default no-op method `decoded_by(&self, decoder: &'static str)`.
  The decode thread calls it with `VideoDecoder::backend()` after the first decoded frame and whenever the
  backend changes (fallback, or a reopened decoder). The default no-op leaves the app window's sink unchanged.
- `crates/lumen-app/src/live_check.rs`: the Sink records the decoder opened and the one that decoded, and the summary says
  `N frames decoded by <decoder> in ...`. (A first version also printed a `decoding with X, not Y` line mid-run;
  the spec review flagged it as not asked for, so it was removed.) Unit test `names_the_decoder_that_decoded_not_the_one_opened`.
- Chose a SessionSink method over a new SessionEvent variant or a StreamStats field, so the window code and
  the stats tests other tasks touch stay unchanged.

## After

Same command with `LUMEN_LOG=info` and the fix:

```
streaming 1280x720 H.264, decoder ffmpeg-vaapi
INFO ... decoding in software
live-check OK: 607 frames decoded by ffmpeg-software in 10.0 s: 60.0 fps average, latency ~4 ms average
```

`live-check --test-host`: OK.

A try that failed: `cargo fmt -p lumen-app` reformatted unrelated lines in `session.rs` and `shell/mobile.rs`.
Those were reverted.

## Not verified

- A GPU that decodes 4:4:4 in hardware (none here). The hardware case was checked another way: the Test host
  with `chroma = "yuv420"` in a scratch config (`scripts/live-check.sh --test-host --config DIR`) decodes on
  VA-API, and the summary read `live-check OK: 604 frames decoded by ffmpeg-vaapi in 10.0 s`.
- Windows D3D11, macOS and Android were not run. The change is platform-free code.
