# B111, B111a: with the Soft keyboard undocked in a smaller window, the Keyboard toolbar stayed behind it after a turn

Result: fixed, in `ios/Sources/KeyboardBridge.swift`, on top of B112, which made the window's size real. B111a finished B111. B111's run ended before it committed, and its fix was on `leftover/B111`.

B97's check missed it. That check turned lumen in full screen only. Its journal lists a smaller window under Not verified.

No unit test: the fault is what iOS reports, and there are no Swift tests.

## Setup

iPad mini (A20 Pro) Simulator, iPadOS 27.2. A Stream from a Test host on port 54989. Reading the log used temporary NSLog lines, which are not committed. The last checks ran on the committed source.

## Before the fix

a. The reported bug, on main's code then (fd7b31a, before B112): the check failed. `before.jpg`: undocked and upright; sideways, the Keyboard toolbar behind the Soft keyboard; upright again, no Keyboard toolbar on the Soft keyboard. The log: the turn's last empty frame was {89,698,981,0}, while lumen's window said 1158x756, so findAfterTurn returned early. Upright again, the size equalled placedIn, so it did nothing. The task's guess was right. The deeper reason was B112's: `UIRequiresFullScreen` made iPadOS tell lumen that its window was the whole screen.

b. With B112 in (today's main), most turns pass: one round trip in `after-b112-only.jpg`, and 10 of 10 turns on 2026-12-28 at normal load. Two faults were left:

- Drag, on today's main Swift code: the check failed. `drag-before.jpg`: dragging the undocked keyboard in a small window covered the Keyboard toolbar. "Undocked" was judged by the window's bottom edge (1069), and the keyboard reached below it (1088).
- Turn, now and then: the check failed. `intermittent-before.jpg` (a build with the drag fix, turn code still main's). iOS never posted the last empty frame that findAfterTurn waits for. The last frame was {57,507,641,0}, mid-turn. So nothing asked, and turning back matched the old size and did nothing.

## Fix

- "Undocked" is judged by the screen's bottom edge, from iOS's last frame. This is the new `undocked` flag.
- lumen no longer waits for one particular frame. After the window's size changes, it calls `reloadInputViews` once when no frame has come for 0.6 s. It calls it again while the last frame is not a true one (as wide as the screen), three times at most, and only within 10 s of the size change.

## After the fix

- `drag-after.jpg`: the drag.
- `after.jpg`: undocked, small window, 10 of 10 turns (B111's run, same source plus NSLog).
- `matrix.jpg`, on the committed source. Rows, top to bottom: small window undocked, split, floating, docked; full screen undocked, split, docked, floating. All turns were right: small window undocked 16 of 16, split 8 of 8, floating 4 of 4, docked 4 of 4; full screen undocked 4 of 4, split 4 of 4 (two runs, one in the picture), docked 4 of 4, floating 8 of 8.
- A floating Soft keyboard may lie over part of the Keyboard toolbar where the person parked it, as before. Resizing the window by its corner with a floating Soft keyboard up was right too.
- By design: with 113 points or more of room under the Soft keyboard, the Keyboard toolbar stays at the window's bottom, in full view (`clear_height`).

## Tried and failed

- Stopping for good at the first true frame: 1 of 8 turns still failed. The turn's late empty frame can come after the true one. So a true frame now only calls off the waiting ask.
- Repeating the drag pair on 2026-12-28: small swipes moved the keyboard by uneven amounts or made it float. So there is no new pair. B111's drag pictures stand.

## Crashes

In the Simulator, lumen crashed in Streams with the known SIGSEGV at pc 0x1c0093800, on main as well (4 of 5 runs of the same check). It also crashed four times with SIGTRAP at 0x1e675af10, seconds after a turn. Each of those four logs has Apple's MTLSimDriver and no lumen frame, as in T163. Main was not seen to give the SIGTRAP in this run, but T163 and B97 had one before this fix. The Test host also stopped a few times. Restarting it before each run helped.

## Not verified

- The 10 s limit. It was added after the spec review, once the Simulator device was gone, and is compiled only. Inside the 10 s nothing changed, so the turn checks above still hold.
- Typing on a floating Soft keyboard within 2 s of a turn. Its frame is never a true one, so lumen loads it up to three times (main: once). It is not skipped, because an undocked keyboard's mid-turn frames can be as narrow.
- A real iPad.
- Moving the window by its title with the Soft keyboard up.
- Resizing the window with an undocked or split Soft keyboard up.
- The exact time until the Keyboard toolbar is back. Pictures were taken 9 s after each turn.

## Left in place

Nothing on this desktop's Simulator: the device is deleted and its lock is given back. The Test host container is removed.
