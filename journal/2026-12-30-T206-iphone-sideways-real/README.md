# T206: the sideways picture on a real iPhone, above the Keyboard toolbar

Result: passed on the real iPhone 15 Pro, 2026-12-30. No product code changed. Held sideways with the Soft keyboard
hidden, the Host's desktop ends above the docked Keyboard toolbar, and the red marker at the bottom is whole.

Date: 2026-12-30
Branch: task/T206

## Task

Check B158's fix on a real phone: a Stream from the Test host, held sideways, with the Soft keyboard hidden. The
desktop's last row must be above the docked Keyboard toolbar.

## Setup

- Client: this branch's iOS app, built on Linux (the Mac did not answer) and signed with
  `scripts/iphone-check.sh build` and `sign`. A fresh install, with default settings.
- Host: the Test host at 1920x1080 over the LAN, on its own name and port.
- Marker: a red xterm window, labelled "BOTTOM OF THE HOST DESKTOP", along the desktop's bottom edge.
- The steps are in `check.sh` beside this README. Its `phone` step is `scripts/iphone-check.sh`'s own phone step
  (Pairing, Stream, pointer, typing). It passed too with this build.

## Sideways

Measured on the 2556x1179 screenshot, at column 2100:

- Desktop rows 0 to 985.
- Row 986 is black.
- The Keyboard toolbar is rows 987 to 1118, with black below it.
- The desktop's columns are 402 to 2153.
- The red marker is whole, right above the toolbar.

Turned upright and sideways again, the rows around the marker and the toolbar are the same. Upright, the wide desktop
sits in the middle of the screen.

Picture: before-after.jpg. Its top half is the released 0.7.0, without B158. Its bottom half is this branch. Before the
fix, the desktop goes on behind and below the toolbar to the bottom of the screen, columns 231 to 2324, and the
marker shows under the toolbar.

## Tried and failed

- The first run failed, because the app installed was not this branch's. The session had built the app, then waited
  for the phone. Meanwhile task T204 ran in the same worktree and left its signed IPA of the released 0.7.0 in
  `target/iphone-check/`. This was found from the IPA's date and the git reflog. The app was rebuilt, signed and the
  run repeated. The first run became the "before" picture. Lesson: after `wait-for`, build and sign again before the
  phone step.
- A rerun stopped at "Add never showed", because the phone was still turned sideways. The phone step needs it
  upright, so `turn PORTRAIT` comes first.

## Not verified

- An iPad held sideways (none here).
- A Host with a Virtual display held sideways, the size lumen asks for.
- The other sideways direction, with the Dynamic Island on the other side.
- A phone turned by hand. Every turn was a WebDriverAgent call.

## Left in place

- lumen (this branch's build) stays installed on the test iPhone, with the Test host saved. The Test host itself is
  removed.
- The phone is upright again, and its lock is given back.
