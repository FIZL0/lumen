# F81a1 Picture slide: checked in the Simulator

## Result

The Picture slide passed after one fix. Checked in an iPhone 18 Pro Simulator, iOS 27.2, on this desktop. The Stream
came from a Test host of this worktree (port 28989, debug log, desktop 1920x1080, H.264 software encoder). The mode was
Trackpad mode, and Resolution was at Follow window.

One bug was found and fixed. After the fix the Picture slide passes. A real iPhone is not checked.

## Purpose

Check F81a's Picture slide in the Simulator, upright and sideways, at the fit and at 2x, with the Soft keyboard up and
hidden.

## Bug

`before-fix.jpg`: the pointer was low. The phone was turned from upright to sideways, then the Soft keyboard was shown.
The picture slid only 112 points, and the pointer was behind the keyboard, at about 257 points. The Keyboard toolbar's
top was at 178.

Cause: turning starts the Stream again at another size (2622x1476 to 2622x1206). TouchTrackpad::set_stream_size forgot
the pointer on any size change (from F72). So the slide centred on the middle of the picture.

Fix: set_stream_size in crates/lumen-app/src/shell/touch.rs keeps the pointer at the same fraction of the picture. A new
Stream starts with a new TouchTrackpad, so nothing is carried over to another Host. slide_picture and set_keyboard
needed no change.

Test: a_turn_that_starts_the_stream_again_at_another_size_keeps_the_pointer in
crates/lumen-app/tests/keyboard_view.rs. keyboard_view (12), keyboard_follow (10) and pinch_zoom (12) pass. The new test
fails on the old touch.rs.

The spec review found that the pointer is a fraction of the drawn picture, so it went wrong when Portrait mode turns the
picture another way. set_picture now turns the pointer with it
(a_picture_turned_another_way_keeps_the_pointer_at_its_place_in_the_stream). This was added after the Simulator run.

## Check

`upright.jpg`, left to right: fit before, Soft keyboard up, hidden. Then 2x before, up, hidden. These were taken on the
build before the fix.

`sideways.jpg`, left column at the fit, right column at 2x, top to bottom: before, Soft keyboard up, hidden. These were
taken on the fixed build, after a turn.

In `sideways.jpg` at 2x the pointer is below the screen before and after: only its place with the keyboard up can be seen.

In each set:

- With the Soft keyboard up, the pointer is above the Keyboard toolbar.
- Hiding the Soft keyboard gives the same screenshot as before. At the fit only the Host's clock hands differ. At 2x
  there is no difference over a 5% threshold.
- The count of mouse packets in the Test host's debug log did not change on showing or hiding: 81 upright, 133 sideways.

Size kept:

- Upright, the picture is 226 points high before and with the keyboard.
- Upright at 2x, the terminal window is 262 points high both times.
- Sideways at the fit, the terminal is 374 points wide both times.
- Sideways at 2x, in another run with a Stream started sideways, the distance from the picture's left edge to the
  pointer in its middle (Host x 960 of 1920) is 715 points. That is half of the 2x width, which is twice the 714 points
  the picture is wide at the fit.

A video of showing and hiding the keyboard sideways at 2x showed the picture and the toolbar move together over many
frames, not in one jump. The video was not kept.

Upright again on the fixed build, after turning back: at 2x and at 4x, the pointer was above the toolbar and the view was
restored, with no mouse packets on showing or hiding. Not at the fit: the pinch meant to go back to the fit was taken as
a one-finger move.

## Found, not fixed

lumen's idea of the pointer is a guess, summed from relative moves. It differs from the Host's:

- when the Host's desktop is not the Stream's size (here 1920x1080 against 2622 wide),
- when the Host puts black bars in the Stream,
- before the pointer has moved or touched an edge.

Upright at 2x, the pointer was 33 points right of the middle. In the Stream started sideways, it was at 737 of 874 points
instead of the middle. It stayed in view each time. A larger error could leave it out of view.

Filed as B98.

Simulator only: after a turn, the Simulator still gives lumen the upright safe area. Its own status bar clock is in the
upright place too. So the Dynamic Island covers Esc in the sideways pictures with the Soft keyboard up. The Host list
showed the same. T115 passed sideways on the real iPhone 15 Pro.

## Tried and failed

- Test host port 55989 was taken by another program, so the Test host used 28989.
- In the first Stream, the Simulator stopped answering and was rebooted.
- lumen crashed twice with the Simulator's SIGSEGV at the same address (pc 0x1c0093800). One crash was on the unchanged
  build, one on the fixed build. Screenshots taken after the second crash were thrown away, and the run was repeated.

## Not verified

- A real iPhone, and how the slide feels on one.
- Upright at the fit on the fixed build. It passed before the fix, and the fix only acts when the Stream's size changes.
- A picture turned by Portrait mode, in the Simulator. Only the offline test covers it.
- Direct touch and Touch passthrough in the Simulator.

## Left in place

Nothing. The Simulator device was deleted, the Test host and its state were removed, and the Simulator lock was given
back.
