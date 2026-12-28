# B120: a 4:4:4 Stream the device cannot decode now starts again at 4:2:0

When the device's decoder refuses a 4:4:4 Stream, lumen now sets the Stream up again at 4:2:0 by itself. The app
stays open on the Host (/resume). The person does not have to do anything.

## Cause

On a refusal, `crates/lumen-app/src/decode_feed.rs` only reset the decoder, made a new one, and asked the Host for
IDR frames. Nothing told the Stream that this decoder can never decode this Stream. So it went on for
ever with no picture. An `Unsupported` error from send did not even get a new decoder, only resets.

Why B33's check missed it: B33 fixed the decoder name in the Stats overlay when FFmpeg falls back to software. Its
unit test and `scripts/desktop-check.sh` ran on Linux, where FFmpeg falls back by itself and a picture always
comes. No check had a decoder that refuses 4:4:4 with no fallback of its own. And macOS and iOS did not ask for
4:4:4 at all before F83.

## What changed

- `crates/lumen-app/src/decode_feed.rs`: new `Fed::refused`. It is set when the decoder failed again after its
  reset and no picture ever came out since the Stream started.
- `crates/lumen-app/src/session.rs`: the decode thread asks the session for 4:2:0 (enum `DecoderAsk`).
  On a refusal, `run_with_fallback` first waits until the first audio ping has left plus 150 ms (`PING_ARRIVES`).
  Then it takes the Stream down, remembers the codec in the new `Refused444` and runs the Stream again. `stream_config` then asks for 4:2:0 for that codec. A 4:2:0 Stream never does this, so there is no loop.
  A decoder that showed a picture and then died still gets a new decoder at 4:4:4, as B20 made it.
  `Session::start_with_decoder` takes a function that makes the decoder, for tests. Ending the Stream and its app
  while it falls back now closes the app: `asked_to_stop` knows the app the first run started.
- `crates/lumen-app/src/hosts.rs`: `Connected` holds the `Refused444`, and its clones share it. A Stream started
  again on the same connection (window resize, display switch, network drop) asks for 4:2:0 at once.
- `lab/host.rs`: the fake Host remembers which Chroma each Stream was asked for (`asked_444`).

## Spec review

A spec review found that the refusal was forgotten on each restart, and that ending the app during the fallback
left it open. Both are fixed here. The tests are `a_stream_started_again_after_the_fallback_asks_for_420_at_once`
and `the_app_closes_when_asked_during_the_fallback`. The second was not shown failing on the code before the fix:
the moment is too short to hit on purpose. The review also named the failed copy, which is under Limits.

## Checked

Failing on main's code (before the fix): with only the test seam added (`start_with_decoder`, `asked_444`) and
main's decode logic, `cargo test -p lumen-app --test chroma_fallback` failed 3 of 5. The failing tests were
`a_decoder_that_fails_on_444_gets_420`, `a_decoder_that_does_not_support_444_gets_420` and
`a_decoder_whose_444_pictures_come_out_as_errors_gets_420`. Each timed out waiting for a picture after 10 s. The
two control tests passed.

After the fix: all 7 `chroma_fallback` tests pass. There were 5 at the time of the first run. The `decode_feed`
tests (20), the `stop_app` and `stream_restart` tests pass. `scripts/check-targets.sh` passes for iOS, Android,
Windows and macOS. The `chroma_fallback` tests do not run on macOS: the fake Host offers only H.264, which
VideoToolbox is not asked for in 4:4:4.

## Limits

- The refusal is remembered until lumen connects to the Host again. Then 4:4:4 is tried once more.
- When a decoder gives a 4:4:4 picture but copying it to memory fails, there is no fallback. That failure is only
  logged, as before.
- The person's Colour setting is not changed. It still says 4:4:4 when able.

## Live checks (2026-12-28)

Three Live checks. Each used a temporary build that is not committed.

- iPhone 15 Pro, temporary build that also asks for H.264 4:4:4, against the Test host with its software encoder.
  `iphone-check` passed, but nothing was refused. The Host's log says "profile High 4:4:4 Predictive", and the phone
  showed the right picture. So a real iPhone 15 Pro takes H.264 4:4:4. Its output is 4:2:0 (NV12), so nothing is
  gained. The refusal (-8969) in B106's journal was seen in the Simulator only. The comment in `session.rs` is about
  VideoToolbox in general, and is left as it is.
- Linux, temporary build that treats every 4:4:4 Stream as refused, against the Test host (Sunshine). The fallback
  worked, but the /resume took 10 s. Cause: lumen sends the first audio ping 250 ms after the start
  (`AUDIO_PING_DELAY`, B80), and left before it. Sunshine waits for that ping until its "Initial Ping Timeout"
  (10 s), and answers no /resume before that. Fix in `session.rs`: see "What changed". After the fix, the second
  request came 2.4 s after the first. The fake Host has no such wait, so no unit test shows this.
- iOS Simulator (iPhone 18 Pro, iOS 27.2), the same temporary H.264 4:4:4 build: a real refusal. The log has
  "VideoToolbox decode failed: OSStatus -8969 again after a reset", then "starting it again at 4:2:0", and the
  desktop appeared. 2.4 s from the first request to the second. `simulator.log` (lumen's lines) and
  `simulator-420.png` are in this folder.

State put back: the Simulator device is deleted, and the Test host is removed.

Left over: the iPhone 15 Pro keeps the temporary H.264 4:4:4 build, because other tasks held the phone. It streams
normally, and the next `scripts/iphone-check.sh` installs lumen fresh.

## Not verified

- A Mac: mba does not answer ssh.
- An older iPhone or iPad that refuses HEVC 4:4:4. The refusal was tested with H.264 in the Simulator.
- An Apollo Host.
