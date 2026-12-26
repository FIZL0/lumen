# T156 Trackpad pointer stays in view on a phone: passed

Passed on the real iPhone 15 Pro and in the iPhone 18 Pro Simulator. No bug in B98; lumen's code was not changed.

What "in view" covers: with the Soft keyboard up, and after any move. Between the pinch and the keyboard the corner can be
off screen (iphone.jpg, third picture; also sideways): a pinch at the middle of the screen zooms there and does not follow the pointer. B83
and F81b chose that, so a person can look at another part of the picture; opening the keyboard or moving brings the
pointer back, as seen here.

## Real iPhone 15 Pro

Run on the rig (WebDriverAgent), with the same build. The Test host ran at 1280x1024 on the LAN address. `pointer-check.sh` ran in one hold of the phone. It first runs `scripts/iphone-check.sh phone`, which passed: 70 pointer moves, 2 button events, and the typed text was right.

Then, upright only, at the bottom right corner:

- The Host's pointer was at the corner: 1279,1023.
- A pinch to 2x.
- Soft keyboard up: the corner was in view above the Keyboard toolbar. Mouse packets were 346 before and after the zoom and the keyboard.
- Pull back: the pointer was at 1238,1004, in view.

Picture iphone.jpg, left to right: before, corner, 2x, Soft keyboard, moved back. The phone had a third-party Soft keyboard chosen (left by another project), as tall as in the picture.

## Simulator

iPhone 18 Pro Simulator, iOS 27.2, Trackpad mode, Resolution Follow window. The app was main b80c93f, which has B98. The Test host of this worktree ran at port 28989, with a debug log. xdotool was added to read the Host's pointer.

- Desktop 1280x1024 (bars left and right): upright, all four corners at 2x. Sideways, all four corners at 2x and at the largest zoom.
- Desktop 3200x900 (bars above and below): upright, bottom right and top left at 2x.
- Each time, the pointer's tip was in view above the Keyboard toolbar with the Soft keyboard up. Showing the keyboard sent no mouse packet. A pull back from the corner moved the Host's pointer at once. No relative packet in the whole run.
- Start: the Host's pointer was put at 100,900 before; after the Stream showed, it was at 640,512 (the middle). On 3200x900 it was 1600,450.
- Seen: turning upright to sideways moved the Host's pointer from 1259,10 to 1279,10. It keeps its part of the picture, and the bars are wider sideways.

## Pinch on the rig

A two-finger pinch does work on the rig. It goes through WebDriverAgent with two W3C pointers: the `pinch` in pointer-check.sh. F56 and docs/checks.md said it could not.

## scripts/iphone-check.sh fix

It counted only relative mouse packets. B98 made them absolute, so it would have failed wrongly. It now counts both. The real iPhone run above proves it.

## Pictures

- upright.jpg: Simulator, 1280x1024. Top row: Soft keyboard up at each corner. Bottom row: after moving back.
- sideways.jpg: Simulator, sideways.
- wide-desktop.jpg: Simulator, 3200x900. The last frame is the home screen after the Simulator crash.
- iphone.jpg: the real iPhone 15 Pro, as above.

## Filed

- B100: turning the phone moves the Host's pointer on a desktop of another shape.
- R65: find out if lumen can freeze when the Host goes away and the phone is turned (seen once, Simulator only).

## Tried and failed

- The phone was taken by other projects' tasks three times before it could be locked.
- The first zoom-out pinches sideways landed on the Keyboard toolbar, so the first sideways round ran at the largest zoom.
- lumen's network threads used about 200% CPU in the Simulator (recv called again and again; the Simulator's sockets seem to say readable when they are not; not proven).
- lumen froze when the Test host was removed and the phone was turned right after. The main thread was waiting; not explained. Relaunched.
- lumen crashed once after the last step, SIGSEGV at pc 0x1c0093800: the Simulator's crash F81a1 saw.

## Not verified

- Real iPhone sideways, its other three corners, and the 3200x900 desktop on it. (The Simulator passed upright and sideways for 1280x1024, and upright for 3200x900.)
- 3200x900 sideways, anywhere.
- An Android phone (none on adb).
- An Apollo or Windows Host: not tried. The task's steps are about the phone, and the Host here was Sunshine on Linux.
- pointer-check.sh does not judge the last steps itself: it prints the Host's pointer and saves pictures to look at.

## Left in place

- Nothing of ours is running.
- The Simulator device, the Test host and its state were deleted.
- lumen's test build stays installed on the iPhone 15 Pro, as after every `scripts/iphone-check.sh` run.
