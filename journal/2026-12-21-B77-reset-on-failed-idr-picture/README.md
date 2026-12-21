# B77: reset, then replace, a decoder whose IDR frame's picture fails

## What was reported

Found by reading the code in B76, not seen on a device. When an error came out of `receive` for the IDR frame too, `DecodeFeed::feed` in crates/lumen-app/src/decode_feed.rs only asked for another IDR frame. It did that for ever, and the picture stood still.

## Why B20's check missed it

B20 fixed a decoder whose codec service died on the emulator. Its check used a fake decoder that failed in `send`. The fake's `receive` always answered `Ok(None)`.

B20 only acted on errors from `send`. It cleared `after_reset` as soon as `send` answered Ok. So a decoder that takes every frame and fails only at its output never reached that code.

## Reproduced before the fix

With the new tests added on main's decode_feed.rs, `cargo test --locked -p lumen-app --test decode_feed` FAILED: 14 passed, 4 failed (before.txt). The four:

- a_decoder_whose_every_picture_fails_is_reset_once_and_then_replaced ("the picture of an IDR frame failed: reset the decoder"), the main one
- a_decoder_whose_every_picture_fails_late_is_reset_once_and_then_replaced
- a_decoder_that_gave_a_picture_since_its_reset_is_reset_again_and_not_replaced
- a_failure_in_send_and_one_in_the_picture_count_together

The guard a_predicted_frame_whose_picture_failed_does_not_reset_the_decoder passed before and after the fix, as it should.

## Fix

- The step remembers the frames inside the decoder: those it took whose picture or error has not come out (`inside`, at most 64). A picture clears its own frame and the ones before it. An error carries no timestamp, so it is taken for the oldest frame's.
- When that frame is an IDR frame, the decoder failed. The first time, it is reset. If no picture came out since that reset, the step asks for a new decoder (reopen).
- So this also works for a decoder that reports its failure late, while the next predicted frame is fed.
- `after_reset` is now cleared by a picture coming out, not by `send` answering Ok.
- Errors from `send` and errors from the output share the same path.
- A failed predicted frame is still only lost, with one IDR request.

## Found by the spec review

The first version took any error for the IDR frame's until a picture came out after it. So a predicted frame's late error, coming out just after the next IDR frame went in, reset the decoder. The new test a_predicted_frames_late_error_is_not_taken_for_the_next_idr_frames failed on that version (19 passed, 1 failed) and passes with the list of frames above.

## Changed test

a_decoder_that_works_after_its_reset_is_kept used a fake that never gave a picture. Taking a frame no longer proves the decoder works, so the fake now gives a picture.

New test: a_decoder_that_only_takes_frames_after_its_reset_is_replaced. It covers the other side. It was added with the fix, so it was not run on main.

## Checks after the fix

- `cargo test --locked -p lumen-app --test decode_feed`: 20 passed, 0 failed (after.txt).
- Clippy on the lib and on this test: one warning, large_enum_variant about ScreenSaverHold. That code is not part of this task.

## Limits

- A decoder that drops a frame with no picture and no error leaves that frame in the list until a later picture comes out. An error before then is taken for the dropped frame's, so a reset can come one or more IDR frames late, or once without need.
- If a new decoder fails in the same way, it is reset and replaced again. That happens once per IDR frame each, as in B20.

## Tried and undone

`cargo fmt -p lumen-app` reformatted 25 files that the task does not touch. They were restored. Only the two task files changed.

## Not verified

- A real decoder whose every picture fails: VideoToolbox on iPhone and Mac, MediaCodec on Android. The devices were not tried. No way to make such a failure on demand is known.
- The full workspace test suite was not run in this session. The runner runs it at the merge.
