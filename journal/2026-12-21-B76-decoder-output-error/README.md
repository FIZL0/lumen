# B76: a decoder error in place of a picture asks for an IDR frame

## What was reported

Found by reading the code in B72, not seen on a device. `DecodeFeed::feed` in crates/lumen-app/src/decode_feed.rs only logged an error from the decoder's `receive` at debug level. It did not ask the Host for an IDR frame.

VideoToolbox reports a failed decode through its output callback, so the error comes out of `receive` in place of a picture. The predicted frames after it may fail too. Then the picture stands still.

"Still broken after B46" in the task line does not apply here. B46 reconnects a Stream after an ordinary Host stop. Its check (host_restart_reason) never runs a decoder or DecodeFeed.

## Why the old tests missed it

The older decode_feed tests used a fake decoder whose `receive` always answered `Ok(None)`. So an error from `receive` never came up in them.

## Reproduced before the fix

On main's decode_feed.rs, with the new tests added: `cargo test --locked -p lumen-app --test decode_feed` FAILED, 8 passed and 3 failed:

- an_error_instead_of_a_picture_asks_once_for_an_idr_frame_and_waits_for_it ("a picture that failed breaks the next ones: ask for an IDR frame")
- an_idr_frame_whose_picture_failed_is_asked_for_again
- an_error_while_a_full_decoder_is_emptied_loses_a_predicted_frame_but_not_an_idr_frame

## Fix

- An error from `receive` makes the frame lost. The step asks for one IDR frame, then drops predicted frames until an IDR frame comes.
- If that IDR frame's picture fails too, the step asks again. It asks once per IDR frame, not once per frame.
- The same error was also swallowed while emptying a decoder that answered `Full`. There it belongs to an earlier frame. So a predicted frame is lost, but an IDR frame still goes in.
- After an error the step goes on emptying the decoder, up to 16 errors. Found by the spec review: an error left behind was taken for the next IDR frame's, and wasted that frame. Two tests cover it: errors_left_in_the_decoder_are_not_taken_for_the_next_idr_frames failed on the first version of the fix, and a_decoder_that_only_gives_errors_does_not_hang_the_step guards the bound.
- No reset of the decoder on such an error. The task asked for a lost frame only.

## Checks after the fix

- `cargo test --locked -p lumen-app --test decode_feed`: 13 passed, 0 failed (11 old and new, plus the 2 from the spec review).
- Clippy is clean for the crate's lib and for this test.

## Limits and choices

- A decoder that gives one error and would have recovered by itself now holds the picture until the next IDR frame. That is about one round trip to the Host.
- If every IDR frame's picture fails, the decoder is neither reset nor remade. The picture stands still. This is filed as a follow-up, B77 (`plan add`, after B76, with `--force` because it is different work).

## Not verified

- A real failed decode on an iPhone or Mac (VideoToolbox). No way to make one on demand was looked for.
- The full workspace test suite was not run in this session. The runner runs it at the merge.
