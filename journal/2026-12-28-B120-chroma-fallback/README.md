# B120: a 4:4:4 Stream the device cannot decode now starts again at 4:2:0

When the device's decoder refuses a 4:4:4 Stream, lumen now sets the Stream up again at 4:2:0 by itself. The app
stays open on the Host (/resume). The person does not have to do anything.

## Cause

On a refusal, `crates/lumen-app/src/decode_feed.rs` only reset the decoder, made a new one, and asked the Host for
IDR frames. Nothing told the Stream's session that this decoder can never decode this Stream. So it went on for
ever with no picture. An `Unsupported` error from send did not even get a new decoder, only resets.

Why B33's check missed it: B33 fixed the decoder name in the Stats overlay when FFmpeg falls back to software. Its
unit test and `scripts/desktop-check.sh` ran on Linux, where FFmpeg falls back by itself and a picture always
comes. No check had a decoder that refuses 4:4:4 with no fallback of its own. And macOS and iOS did not ask for
4:4:4 at all before F83.

## What changed

- `crates/lumen-app/src/decode_feed.rs`: new `Fed::refused`. It is set when the decoder failed again after its
  reset and no picture ever came out since the Stream started.
- `crates/lumen-app/src/session.rs`: the decode thread asks the session for 4:2:0 (enum `DecoderAsk`).
  `run_with_fallback` takes the Stream down, remembers the codec in the new `Refused444` and runs the Stream
  again. `stream_config` then asks for 4:2:0 for that codec. A 4:2:0 Stream never does this, so there is no loop.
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

## Live check on the iPhone 15 Pro

(pending)

## Not verified

- A Mac: mba does not answer ssh.
- Older iPhones and iPads that refuse HEVC 4:4:4.
- The fallback on a real Apollo or Sunshine Host other than the Test host.
