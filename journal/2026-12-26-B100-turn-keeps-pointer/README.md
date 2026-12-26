# B100 Turn keeps pointer: fixed

## Result

Fixed. Turning the phone in Trackpad mode leaves the Host's pointer where it is on the Host's desktop.

## Why B98's check missed it

B98's turn test, a_stream_that_comes_back_at_another_size_puts_the_pointer_where_lumen_thinks in
crates/lumen-app/tests/host_pointer.rs, compared the Host's pointer with lumen's guess only after the turn. lumen sends
its guess to the Host, so the two always agree, also when both are in the wrong place. The test never compared the
Host's pointer with where it was before the turn. B98 also chose to keep the pointer at the same part of the picture.

## Failing on main before the fix

The new offline test turning_the_phone_leaves_the_hosts_pointer_where_it_is failed on main's code:

"(1280, 1024) (0.98, 0.01) light: turned to (1206, 2622), the Host's pointer went from (1252.0, 15.3) to (1140.0, 15.3)"

Live on main's build, with turn-live.sh in this folder, the pointer went from upright 743,461 to sideways 765,461.

A first version of the test moved the pointer to the corner. There, 1280x1024 passed on main, because a pointer at the
desktop's edge is held there. The first live runs did the same. So the pointer has to be away from the edge.

## Fix

1. TouchTrackpad::stay_on_desktop in crates/lumen-app/src/shell/touch.rs is called from see_frame on the first picture
   of another size. It works out the pointer's place on the desktop from the old Black bars and puts it at the same
   place inside the new ones. The part of a Picture zoom or Picture slide that shows moves along by the same amount, so
   a pointer in view stays in view. shell/draw.rs gives the presenter that zoom.
2. BlackBars in crates/lumen-app/src/black_bars.rs carries the desktop's shape over to the new size, as the bars
   expected there. They are used where the first picture allows them, because one picture alone may be all black or
   dark at its edges. A first picture with something in the expected bars means the desktop took another shape: then
   only that picture counts.

Spec review found that zoomed in without the Soft keyboard, the pointer could leave the view after a turn. The first
version scaled the zoom's centre with the desktop. This is fixed. a_zoomed_picture_still_shows_the_pointer_after_a_turn
now covers it with and without the Soft keyboard, and it failed before this fix. Two earlier tries failed too: starting
from the zoom's centre as the picture's edges hold it, because at that moment the fit is still the old Stream's in the
turned window.

## Check

Offline tests in crates/lumen-app/tests/host_pointer.rs cover three desktop shapes: bars at the sides, above and below,
and none sideways. They cover upright and sideways turned twice, and a first picture that is light, all black, or dark.

Live, with turn-live.sh in this folder: UI lab in the Phone layout, headless sway, Test host 1280x1024 (Sunshine), window
393x852 (Stream 852x480) to 1920x884 fullscreen (Stream 1920x884) and back. After the fix the pointer went 743,461 to
742,461 and then 743,461, turned back. The 1 pixel is rounding.

## Limits

- A desktop that is dark at its edges can look like it has Black bars. Then the desktop's shape is guessed wrong, and
  the pointer can still move on a turn, as before.
- If the desktop filled the Stream before the turn and takes another shape on the turn, its new bars are found only
  after 120 pictures.
- A Host that makes a desktop of another shape on the turn (Apollo's Virtual display) and whose first picture is black
  gets its pointer placed by the old shape. lumen's guess is still right and the pointer is seen. Only which part of the
  new desktop it is on differs, because the old place has no exact match there. This was raised in review and left as
  it is.

## Not verified

- A real iPhone, the Simulator (T156 saw the bug there) and an Android phone. The live run used the UI lab instead,
  which runs the same shell and touch code.
- Zoomed in and with the Soft keyboard, live. These are covered by offline tests only.
- A live Apollo or Windows Host.
- Portrait mode's turned picture together with a new Stream size.

## Left in place

Nothing. The Test host container, its state and the headless sway were removed by the script.
