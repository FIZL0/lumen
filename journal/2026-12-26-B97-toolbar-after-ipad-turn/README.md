# B97: the Keyboard toolbar stayed behind an undocked or split Soft keyboard after an iPad turned

Result: fixed, in `ios/Sources/KeyboardBridge.swift` only (`findAfterTurn`). No Rust change and no new unit test: the
fault is what iOS reports, and there are no Swift tests. The check is the Simulator pair of pictures.

## Setup

iPad mini (A20 Pro) Simulator, iPadOS 27.2. Stream from this worktree's Test host (port 55989).

## Before the fix

Reproduced on main's code (fadf8d7 plus NSLog lines). It failed: `before.jpg`.

- Top: undocked, upright, then sideways. The toolbar is behind the keyboard; only a strip shows.
- Bottom: split, upright, sideways, upright again. Esc to Super is covered sideways and covered again upright. T153 had
  reported the split turn back to upright as uncovered; here it was covered on main too.

## Cause

From the log. The first guess, that the report came before the window had its new size, was not it. The next guess,
center set before bounds, was wrong too: bounds is set first.

After the turn iOS moves the `keyboardLayoutGuide` but keeps its old width (756 in a window 1158 wide). It does not
refresh the width until the keyboard is touched; the log had nothing for over 10 s.

The keyboard notifications give no true frame either:

- undocked: first an in-between empty frame, then an empty frame on the bottom edge (0,756,1158,0);
- split: the old frame, moved down below the window (0,745,756,336).

So lumen reported height 0, and the toolbar went to the bottom.

## Fix

Once per turn, when that last frame comes, call `reloadInputViews()` on the hidden field. iOS then posts the true frame
and refreshes the guide 0.2 to 0.5 s later. It is not done for a docked keyboard, whose frame is true. A floating
keyboard gets one harmless reload per turn.

The toolbar sits at the bottom for roughly 1 to 2 s during the turn, then goes on top.

## After the fix

Same check passed: `after.jpg`. Top: undocked. Bottom: split. Each was turned upright, sideways, upright; the whole
toolbar was on top each time.

Esc: undocked, 2 key packets sideways and 2 upright. Split, 2 key packets sideways.

The last build, from the committed source without logging, was turned both ways undocked, split (at the very bottom
edge) and docked: fine. Floating, turned both ways on the build with logging: fine.

## Tried and failed

- A second guide in a new child view. It said the keyboard was docked away: 25 points at the bottom.
- Reloading at the first frame that is as wide as the window. Too early when turning upright: wrong place.
- Matching only the empty frame. Missed split.
- Toggling `followsUndockedKeyboard`, and taking and giving back the focus: no result, as lumen was not streaming in
  those runs. Not repeated, because `reloadInputViews` worked.

## Crashes

- lumen crashed several times in Streams with the Simulator's known SIGSEGV (pc 0x1c0093800), on several builds, also
  before any turn.
- Once, SIGTRAP about 2 s after a reload: libdispatch's own "BUG in libdispatch" check on a background thread. Not
  seen again in the later turns. Taken as the Simulator's fault, but not proven.
- The Test host's Sunshine crashed once in PulseAudio when a client was killed. Restarted.

## Not verified

- A real iPad (none in reach, see T154).
- Split Esc after turning back upright. lumen had crashed in the Simulator before the tap; the picture shows Esc
  uncovered.
- A turn while lumen is in the background.
- The cause of the SIGTRAP.
- After the review, `findAfterTurn` converts the frame from screen to window coordinates, as `reportHeight` does. That
  was compiled, not turned again in the Simulator: the logs show both frames equal at the end of a turn in full screen.
  A lumen window smaller than the screen was not tried.

## Left in place

Nothing. The Simulator device is deleted, the lock is given back, and the Test host and its state are removed.
