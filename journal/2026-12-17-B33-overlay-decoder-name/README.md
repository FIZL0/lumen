# B33: the Stats overlay named the wrong decoder

The Stats overlay showed `ffmpeg-vaapi` for a 4:4:4 Stream that FFmpeg decodes in software. The log said
"decoding in software", so the two disagreed.

## Cause

The Stream's session already tells its sink which decoder decoded the frames: `SessionSink::decoded_by`,
sent after the first decoded frame and again on each change. B24 added it for the live check only. The app
window's `Sink` in `crates/lumen-app/src/shell/mod.rs` never implemented it, so it fell to the trait's no-op
default. The overlay kept the name from `SessionEvent::Started`, which is the decoder opened before any frame
arrives.

Why B20's check missed it: B20 (reopen a dead decoder) checked that the picture moves again after the Android
codec service is killed. A `decode_feed` unit test checked that the decoder is replaced. Neither looked at the
name the overlay shows. The name never reached the window, before or after B20.

## What changed

- `crates/lumen-app/src/shell/mod.rs`: the window's `Sink` implements `decoded_by` and sends a new
  `UserEvent::DecodedBy(generation, name)`. `App::on_decoded_by` swaps the decoder name in the overlay's codec
  text, and in the status when the status was that codec text, then logs "frames are decoded by <name>".
- `crates/lumen-app/src/stats.rs`: two pure helpers. `codec_text(width, height, codec, decoder)` builds the
  text, and `with_decoder(codec_text, decoder) -> Option<String>` gives the new text, or `None` when the name is
  already right or the text is not a codec text.
- `crates/lumen-app/tests/decoder_name.rs`: 4 unit tests, all passing. The `stats_overlay` tests still pass.
- After the spec review: the status rule moved out of the shell into `stats::follow_decoder(codec, status,
  decoder)`, so it is unit-tested too (3 more tests: it follows a fallback, keeps a status that says something
  else, and names nothing before the Stream starts). The step from the window's `Sink` through the event loop
  can't be unit-tested (it needs a winit event loop). The desktop check covers it, and it failed on main.
- `crates/lumen-app/src/decode_feed.rs`, named in the brief, is unchanged: the decode thread already sent the
  right name. Only the window never listened.

## Checked

Reproduced on main before the fix, with `scripts/desktop-check.sh` on a headless sway, a Docker Test host and
an AMD GPU. H.264 was asked with chroma 4:4:4. The Stream log said "ffmpeg-vaapi: the device cannot decode this
4:4:4 stream (yuvj444p); decoding in software", but both `stats-1.png` (short line) and `stats-2.png` (Full)
showed "1920x1080 H.264 (ffmpeg-vaapi)". See [before-stats-1.png](before-stats-1.png).

With the fix, the same script's log adds "frames are decoded by ffmpeg-software", and `stats-1.png` and
`stats-2.png` show "1920x1080 H.264 (ffmpeg-software)". See [after-stats-1.png](after-stats-1.png).

Two other checks in `desktop-check.sh` failed the same way on main and with the fix: "the Host got Super
(LeftSuper)" and "the Host got T with Super held". That is the known B32 (Super lost on Wayland), not this task.

## Not verified

- The rename on Windows, macOS, iOS and Android. The code path is the same shared shell code, and only Linux
  could run here.
- A fallback from software back to hardware is covered by a unit test only, not by a live run.
