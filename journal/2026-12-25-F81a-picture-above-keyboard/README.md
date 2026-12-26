# F81a Phone Stream: the Host's picture slides above the Soft keyboard

## What was done

- When a phone's Soft keyboard comes up in a Stream, the Host's picture slides, at the same size, into the window
  above the Keyboard toolbar. The Host's pointer is put in the middle of that area, as far as the picture's edges
  allow. A smaller picture is centred.
- Hiding the keyboard brings the earlier view back exactly.
- Works at the fit and zoomed in, upright and sideways.
- The Host gets no packet for the slide.
- Code:
  - New `crates/lumen-render/src/slide.rs`: `Slide` holds the area height, the picture point to centre, and the
    share of the way gone.
  - `Presenter::slide`.
  - `TouchTrackpad::set_keyboard` in `crates/lumen-app/src/shell/touch.rs` works the slide out.
  - `stream_input::slide_picture`, called from `draw.rs` after the toolbar is laid out and before the picture is
    drawn, so the toolbar and the picture move in the same frame.
  - `soft_keyboard::going_to` (new) tells which way the keyboard is sliding.
  - `draw.rs` and `soft_keyboard.rs` were not on the task's file line. The toolbar's place is only known in
    `draw.rs`.
- Tests: `crates/lumen-app/tests/keyboard_view.rs`, 11 tests, all pass. With the slide turned off in `set_keyboard`,
  6 of the first 9 fail (the last 2 came after that run). The ones that pass either way are height 0, Direct touch mapping, and panning. All 12
  `pinch_zoom` tests still pass.

## Decisions

- The pointer is looked up when the keyboard comes up, and again when the phone turns (found by the spec review). So the picture does not follow the pointer after that.
  Following it is F81b.
- The open More keys row counts as part of the toolbar, so the area is smaller then.
- The slide's progress never goes back while the keyboard goes up, and never goes forward while it goes down. So a
  slide that turns round halfway, or a toolbar that changes height, makes no jump.
- In Direct touch the pointer is where the finger last put it, so `cursor()` is now known there too. Touch
  passthrough has no pointer, so it uses the middle of what was shown.
- Pinching, panning and the zoomed pointer follow also move the slid picture. Without this they would do nothing
  visible while the keyboard is up. Keeping the pointer out from behind the keyboard is still F81b.
- At the fit the picture moves by whole pixels, so a 1:1 picture stays sharp.

## What failed along the way

- Moving by whole pixels when zoomed too would have swallowed pans of under half a pixel per touch update. So
  rounding is now only at the fit.

## Not verified

- The picture sliding in the running app on an iPhone. The Simulator build of this branch builds, but the Simulator was
  locked by T148 on both looks, so it was never started. Filed as F81a1.
- How it feels on a real phone.
