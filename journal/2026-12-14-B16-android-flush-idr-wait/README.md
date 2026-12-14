# B16: after a lost frame, wait for an IDR frame; flush only when Full repeats

## Bug

From R20 (`journal/2026-12-14-R20-android-decoder-flush`): on the Android emulator the goldfish decoder was flushed about every 15 frames. `decode_loop` in `crates/lumen-app/src/session.rs` reset the decoder whenever `send` answered `Full` again after the output was taken, and then fed predicted frames into the empty decoder, with no wait for an IDR frame and no IDR request.

## What I did

- Moved the per-frame step of `decode_loop` into a new module, `crates/lumen-app/src/decode_feed.rs`: `DecodeFeed::feed` returns `Fed { decoded, dropped, request_idr, reset }`. That lets it be tested with a fake decoder (`crates/lumen-app/tests/decode_feed.rs`).
- New behaviour: the first repeated `Full` drops the frame, waits for an IDR frame (predicted frames are dropped until it comes) and asks for one. No flush. If the next frame tried (the IDR) is also stuck, or `send` gives another error, the decoder is reset, and again it waits for an IDR frame and asks for one.
- `decode_loop` sends the IDR request over a channel to the Stream loop, which counts it and calls `control.request_idr()`. Dropped frames are counted in the Stream stats.

## Reproduced

- Before the fix (main's logic moved into DecodeFeed unchanged): 3 of 4 tests in tests/decode_feed.rs failed (`before.txt`). Failing assertions:
  - `assertion failed: !feed(&mut feeder, &mut decoder, 2, Predicted).reset`
  - `assertion failed: failed.reset && failed.dropped && failed.request_idr`
  - `full_twice_asks_for_an_idr_frame_and_drops_predicted_frames_until_it_comes`, panicked at `decode_feed.rs:77`
- After the fix: 4 passed (`after.txt`).
- `scripts/check-targets.sh` (host, iOS and Android `cargo check`) passes; clippy on lumen-app is clean.

## Review

- Kept: the IDR frame is asked for once per lost frame, with no repeat while waiting. The session's own IDR wait does the same, and the request goes over the reliable control stream.
- Kept: predicted frames dropped while waiting count as dropped frames in the Stream stats, as the session's own wait already counts them.
- Reverted: a stray rustfmt change to `shell/soft_keys.rs`.
- Follow-up F39 (raise the log level on Android without root).

## Not verified

- The fix on the Android emulator or a phone. The flush loop was intermittent in R20 (1 of 5 Streams), and checking needs the emulator plus the test host. Not run.
- lumen's decode debug lines on the emulator, which R20 skipped. Still impossible without a code change: Android reads `LUMEN_LOG` only from the process environment (`crates/lumen-app/src/shell/mobile.rs`, `log_level`), which an app cannot get without root. Follow-up filed: also read a `debug.*` system property, which `adb shell setprop` can set without root.
