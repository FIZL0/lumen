# T110: the End confirm popup and the Edge menu's icons on the iPhone 15 Pro (2026-12-22)

Result: both checks passed on the real phone. Before this task they were on the runner's Try these by hand list (T109 moved them there).

## What was done

1. `IPHONE_ME=T110 KEEP_HOST=1 TEST_HOST_BIND=<desktop LAN address> scripts/iphone-check.sh all` passed. The Mac (mba)
   did not answer, so the app was built on Linux. The run did a fresh install, Pairing, a 10 s Stream, trackpad
   input and typing. The LAN address was used because the rig's phone is not on the tailnet (see T78).
2. The phone's lock was taken by hand (`ui-15.sh lock T110`). `scripts/iphone-check.sh` was sourced for its helpers.
   lumen was launched and the Test host was tapped, which started a Stream of the 1920x1080 Sunshine desktop, upright.
3. A swipe in from the left edge (`u swipe 3 1300 600 1300 0.3`) opened the Edge menu, and the menu was screenshotted.
4. End Stream was tapped, and the popup was screenshotted. Then Cancel was tapped, the menu was opened again, End
   Stream was tapped again, and then End.
5. The phone's lock was released (`ui-15.sh unlock`, which closes apps and locks the screen), and the Test host was
   stopped.

## Results

### F76: the Edge menu's icons (passed)

Picture: [f76-edge-menu-iphone.jpg](f76-edge-menu-iphone.jpg).

The menu showed End Stream (red, power button), Next display (monitor), Stats (bar chart), Paste as typing
(clipboard), Ctrl+Alt+Del (padlock), Portrait (phone in a turning arrow), Fit picture (frame corners) and Cancel.
Each icon is at the left of its button, and the words are centred and not covered. The menu looks the same as the
renderer's picture `journal/2026-12-22-F76-edge-menu-icons/edge-menu-icons-upright-light.png`. The phone draws the
panel on black, because the picture area is dark here. The Host key combos rows were not on screen: a fresh install
has none, so the keyboard icon was not seen on the phone.

### F73: the End confirm popup (passed)

Pictures: [f73-end-confirm-iphone.jpg](f73-end-confirm-iphone.jpg), and
[f73-cancel-then-end-iphone.jpg](f73-cancel-then-end-iphone.jpg) (left to right: after Cancel, the popup opened
again, after End).

A tap on End Stream did not end the Stream. It showed the popup "End the Stream?" with the line "The Host closes the
app you are using.", a red End on the left and a dark Cancel on the right, centred over the dimmed picture. The
xclock behind it kept moving, so the Stream was still running. Cancel closed the popup and the Stream went on. End
ended the Stream, and lumen showed the Host list. The layout matches the renderer's
`journal/2026-12-22-F73-end-confirm/end-confirm-upright-white.png`.

## What failed along the way

- The first `ui-15.sh` call gave the task id before `lock`. It takes `lock <id>`, so the call failed with "take
  the lock first". Running it again with the arguments in the right order worked.

## Not verified

- Holding the phone sideways: not tried. The renderer's sideways pictures (F73, F76) were not checked against the
  phone.
- The keyboard icon of a Host key combo row on the phone: a fresh install has no Host key combos, and none was added.
- A tap beside the popup and the Back gesture as Cancel: covered by unit tests only, not tried on the phone.
