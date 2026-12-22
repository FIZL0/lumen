# F75: the More keys panel slides up and fades in

Done: the Phone Stream's ⋯ More keys panel opens with a slide. It rises out of the Keyboard toolbar and fades in over about 200 ms, eased, and sinks back down when closed. Before, it appeared at once. Its sideways scroll keeps its momentum, as it did before.

PHONE CHECK: not run. The slide is verified in tests and in rendered frames, not on a phone (see Not verified).

## What was done

- `overlay::extra_keys` animates the More keys row's openness with egui's `animate_bool_with_time_and_easing` (id `lumen-more-keys-opened`, 0.2 s, cubic_out). egui flips the easing when closing, so the row moves quickly at first both ways.
- New `more_opened()` and `more_offset()`. The offset is a whole row lower when closed and none when open. The row is drawn a row-height times (1 - opened) lower and clipped to above the extra-keys row, so it slides out from behind that row. Its ground and buttons draw at opacity `opened`.
- The toolbar rect grows with the row, so touches on the row still stay with the Stream and do not go to the Host.
- While the row slides down after closing, its buttons take no tap. A new `inert` flag on the buttons makes them hover-only.
- The first frame of a fresh screen shows the row as it is, because egui snaps a new animation. Existing pictures and phone shots are unchanged.
- Momentum: nothing changed. The sideways scroll already came from egui's ScrollArea, and the More keys row uses the same `scroll_row`. The test `a_flick_keeps_scrolling_after_the_finger_lets_go` covers the extra-keys row, and the new `a_flick_keeps_the_more_keys_row_scrolling_after_the_finger_lets_go` (added after the spec review) covers the More keys row.

## Decisions

- The row is clipped to above the extra-keys row, so it slides out from behind that row rather than over it.
- The animation uses egui's `animate_bool_with_time_and_easing` with the 0.2 s time and cubic_out easing.

## Checked

- `the_more_keys_row_is_a_row_lower_when_closed_and_in_place_when_open`: closed, the row is one row lower; open, it is in place.
- `the_more_keys_row_slides_up_eased_and_back_down`: frames 1/60 s apart. After one frame it is part way up and only moving up. At 0.1 s it is more than 75% up. After 0.2 s it is fully up and stays there. Closing mirrors this and the row is gone after 0.2 s. The row's top follows the toolbar's top to the pixel.
- `the_more_keys_row_takes_no_tap_on_its_way_down`.
- `with_the_keyboard_hidden_the_row_is_docked_above_the_home_indicator` now waits 20 frames for the slide before it checks the open height.
- Rendered frames: the ignored GPU test `extra_keys_pictures` now also writes the slide frames (more-opening-1..3, more, more-closing-1..3, more-closed), one frame each about 40 ms apart. `slide-frames.jpg` in this folder is the upright toolbar cropped from those 8 frames, top to bottom. It shows the row rising from behind Esc, Tab, Ctrl and the rest with faded labels at first, then fully shown, then sinking back and gone.

![The More keys panel sliding up and back down, eight frames top to bottom](slide-frames.jpg)

To make the frames again:

`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib extra_keys_pictures -- --ignored`

## What failed

- A first slide test jumped the clock from 0.03 s to 1.0 s. egui then took the whole jump as one frame and showed the row fully open at once. egui's stable dt follows real time once a repaint is asked for, so the test now steps time evenly.
- egui rounds widget rects to whole pixels, so the "row's top = toolbar's top" check allows 0.5 pt.

## Not verified

- The slide on a real phone, iPhone or Android, at the phone's frame rate. No phone recording was made. The frame pictures come from the same egui drawing at chosen times. A phone check (see `docs/checks.md`) can look at it on the device.
- Tapping ⋯ again in the middle of a slide. It reverses from where it is, by egui's design, but this has not been tried on a device.
