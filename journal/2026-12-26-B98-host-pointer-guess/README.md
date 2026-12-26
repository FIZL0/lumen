# B98 Host pointer guess: fixed

## Result

Fixed. In Trackpad mode lumen's guess of the Host's pointer is now right with a desktop of another size, with black
bars, and before the first move.

The offline test passes after the fix. The live check ran on this desktop with a Test host and the UI lab. A real iPhone,
an Android device and the Simulator were not checked.

## Bug

The new offline test is crates/lumen-app/tests/host_pointer.rs. It runs a simulated Host that places its pointer the way
Sunshine does (input.cpp client_to_touchport and video.cpp make_port).

Before the fix, on main's touch.rs, the test failed: a_desktop_of_another_size_keeps_the_guess_right. The Host desktop was 1311x603 in a
2622x1206 Stream. "The Host's pointer is at (0.19, 0.998), lumen thinks (0.557, 0.537)".

Cause: at the fit lumen sent relative moves and summed them in Stream pixels. The Host moves by its own desktop pixels and
its own pointer speed. The starting place was assumed to be the middle. The guess could also enter the black bars, where the
Host's pointer cannot go.

F81a's tests missed this because their Host desktop always had the Stream's size.

## Fix

1. Trackpad mode sends an absolute position with every move, at the fit too. See cursor_position in
   crates/lumen-app/src/shell/touch.rs. The reference size is the Stream's size when the picture is drawn smaller, so
   every spot can be reached.
2. TouchTrackpad::place_pointer sends one position when the Stream shows, at the middle of what is shown. It sends again
   when the Stream comes back at another size. It is called from crates/lumen-app/src/shell/idle_wait.rs, for phones
   only. Showing or hiding the Soft keyboard sends nothing.
3. The new module crates/lumen-app/src/black_bars.rs reads the bars from the luma of each decoded frame. It only accepts
   equal bars on two opposite sides. shell/draw.rs feeds it through TouchTrackpad::see_frame.

A dark desktop edge can look like a bar. So the moves are sent on past it: a real bar stops the Host's
pointer, a dark edge does not. When the pointer or anything else shows there, the bars shrink. They grow again only after
120 pictures that all allow it, for a Host that changes its desktop's shape. The spec review asked for both: at first a
pointer that could not be seen stopped at a dark edge, and new bars were never found. This was added after the live check.

Why the bars are needed: with absolute positions alone, a finger that overshoots into a bar would have to travel back
through the bar before the pointer moved.

## Test change

keyboard_follow's with_the_keyboard_hidden_moves_at_the_fit_stay_relative asserted the old behaviour. It is now
with_the_keyboard_hidden_moves_at_the_fit_still_say_where_the_pointer_goes.

## Check

Live check on this desktop. Test host in its own container (port 28989, Sunshine, desktop 1920x1080). Debug lumen --lab
in the phone layout, on an own Xvfb with a scratch config dir. The mouse acted as the finger.

- The Host pointer was put at 200,900 before the start. After the Stream showed, it was at 961,541.
- All 38 mouse packets were absolute. None were relative.
- With Resolution 2622x1206 there were 239 px bars on the left and right. The saved frame was pure black up to column 238.
  Swiping right 8 times stopped the pointer at 1919. A 50 px swipe back moved it to 1853 at once.
- Tapping the toolbar's keyboard button twice gave 216 mouse packets before and after.

The Simulator was tried first and failed. scripts/build-ios-linux.sh --simulator stopped with "unable to load standard
library for target arm64-apple-ios17.0-simulator". Only the iPhoneOS SDK was found, with no Simulator SDK. The Simulator
lock was also held by B97. So the UI lab was used instead.

## Limits

- Over a dark edge, a pointer that no picture shows is guessed at the supposed bar's edge until something shows there.
- Programs on the Host that need relative moves (3D views) get positions at the fit too, as they already did zoomed in.
- In Trackpad mode the Host's pointer speed no longer matters.
- The pointer cannot leave the streamed screen.

## Not verified

- The two changes after the review, against the Test host. The offline tests cover them.
- An iPhone or Android device, and the Simulator (reason above).
- The Picture slide with a real Soft keyboard. The UI lab shows none. The offline tests cover it.
- An Apollo or Windows Host. Sunshine has the same position code, but it was not run.
- The time that reading the bars takes on a phone. It was not measured.

## Left in place

Nothing. The container and its state were removed, and the Xvfb was stopped.
