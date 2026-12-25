# B83 Zoomed in on the phone Stream: keep the Host's pointer on screen

## What was done

- Fixed the bug: zoomed in on the phone Stream screen, the cursor (the Host's pointer) could leave the screen. Now the
  view pans so the cursor stays on the shown part.
- Code, `crates/lumen-app/src/shell/touch.rs`:
  - Zoomed in (not at the fit), in Trackpad mode, once the Stream size is known, each pointer move is sent as an
    absolute pointer position at lumen's guess. Before, lumen sent only relative moves. The reference size is the
    picture as large as it is drawn, in the Stream's own axes, with rotation undone. So the Host's pointer is where
    the zoom follows it.
  - Before each move while zoomed, a guess off the shown part is first brought to its nearest edge.
  - At the fit, moves stay relative as before.
- Unit test, `touch.rs`: `the_zoomed_pointer_position_lands_where_the_turned_picture_shows_it` checks the absolute
  position matches the picture's own mapping for all four rotations.
- Tests, `crates/lumen-app/tests/pinch_zoom.rs`:
  - `the_view_pans_to_keep_the_pointer_on_screen_past_every_edge` (zoom 8x, swipe the pointer past each of the four
    edges, assert after every update that it is on the shown part and the view panned to that edge). It passed on
    main. F72's follow already works for lumen's own guess, so this test did not reproduce the bug.
  - `zoomed_in_the_host_pointer_goes_where_it_is_shown`: failed on main. The last packet was a relative move
    (bytes `[0,0,0,8,7,...]`) instead of an absolute position at the guessed spot.
  - `a_pointer_a_pinch_left_off_screen_comes_back_on_the_next_move`: failed on main with "the pointer at 3244.4,1385.0
    is off the shown part 0.0,0.0 to 1179.0,2556.0".
- Results: all 12 `pinch_zoom` tests and 165 `lumen-app` lib tests pass. Clippy is clean.

## Causes

- The Host applies its own pointer speed and acceleration (for example Windows "Enhance pointer precision"). Lumen's
  first guess starts at the middle of the view, wherever the real pointer is. So the real pointer drifts off the
  shown part while the guess stays in.
- A pinch that pans the picture leaves the pointer off screen. F72's rule, "pan no more than this move went that way",
  then kept it off.
- F72 only checked lumen's guess, not where the Host's pointer really is, nor a pointer a pinch left off screen.

## Decisions

- After a pinch, warp the pointer into view. Do not jump the view back to the pointer. This keeps the part the person
  panned to. My decision.
- Host-initiated pointer moves (an app moving the pointer) are not seen by lumen. The protocol does not send the
  Host's pointer position. Zoomed in, the next finger move puts the pointer back at lumen's spot.

## What failed along the way

- A `cargo fmt` run reformatted about 30 unrelated files. I reverted them to keep merges clean. Nothing from that run
  is kept.

## Not verified

- On a real phone against a real Host: the feel of absolute moves while zoomed, and the Windows acceleration drift.
  This needs the phone device. No live check was run here.
- The Host moving the pointer by itself cannot be followed, because lumen gets no pointer position from the Host.
