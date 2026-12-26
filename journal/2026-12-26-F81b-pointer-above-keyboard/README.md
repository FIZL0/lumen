# F81b Phone Stream: the pointer stays above the Soft keyboard

## What was done

- With the Soft keyboard wholly up, Trackpad mode keeps the Host's pointer in the area above the Keyboard toolbar, at the fit and zoomed in. The picture pans when the pointer comes near the area's edges.
- Moves are now sent as absolute pointer positions at the fit too, not only zoomed in. So the Host's pointer is where lumen draws it. With the keyboard hidden, moves at the fit are relative as before.
- When the area gets smaller with the Soft keyboard up (the More keys panel opens) or while the keyboard comes up, the picture moves just enough to keep the pointer in the area. The Host is sent nothing for it.
- A zoom or pan made with the keyboard up is kept when it hides. It is held to the full window's edges. With no zoom or pan, the earlier view comes back.
- Code, all in `crates/lumen-app/src/shell/touch.rs`: new `move_picture`, `wholly_slid` and `pointer_held`; changed `move_cursor`, `cursor_position` and `set_keyboard`.
- `crates/lumen-app/src/shell/stream_input.rs` was on the task's line but needed no change. `draw.rs` already gives the Picture slide to the presenter each frame.
- Tests: new `crates/lumen-app/tests/keyboard_follow.rs`, 10 tests. All pass; the final tests were also run against main's touch.rs: 9 of the 10 fail there. `a_view_kept_at_the_lower_edge_is_held_to_the_full_window` passes either way; it guards against a gap. `keyboard_view` (11 tests) and `pinch_zoom` (12 tests) still pass.

## Decisions

- Zoomed in, a pan made by the Picture zoom following the pointer counts as a pan. So it is kept on hiding too. At the fit there is nothing to keep, so hiding goes back to the fit.
- A pointer that a pinch pushes behind the Soft keyboard comes back to the area's nearest edge on the next move. This is what B83 decided for zoomed pictures.
- While the Soft keyboard still slides, the pointer is held by where the picture is going, so it ends in the area without a jump. A pinch made then is kept as a zoom of the earlier view, not as the drawn view, because taking the drawn view over would make a jump.
- The spec review also said a pinch can leave the pointer behind the keyboard until the next move. It is left so, because the brief lists pinch and pan as done and B83 chose this, and holding the pointer in would stop the person from looking at another part of the picture.
- If the pointer moves without a pan while zoomed in, the earlier view comes back on hiding, even if the pointer is then off it. The next move brings it back.

## What failed along the way

- The first version of the lower edge test moved two fingers so far while pinching that it was read as a scroll. The gesture in the test was changed, not the code.
- The first version held the pointer to the whole window while the keyboard slid, so it could end behind the keyboard. The spec review found it.

## Not verified

- How it feels on a real phone against a real Host. The running app on an iPhone or in the Simulator was not checked. Only offline tests were run. The live look at the Picture slide is F81a1, already filed.
</content>
