# T196: the upright picture on a real iPhone with an Apollo Virtual display

Result: passed on the real iPhone 15 Pro (iOS 27.0.1), 2026-12-29. No product code changed. Upright, the desktop
starts right below the status bar and its taskbar is right above the Keyboard toolbar.

Date: 2026-12-29
Branch: task/T196

## Task

Run the check B153 skipped: on a real iPhone held upright, with an Apollo Host's Virtual display, the desktop's top is
below the status bar and its taskbar is above the Keyboard toolbar.

## Setup

- Client: this branch's iOS app, built on Linux (the Mac did not answer) and signed with
  `scripts/iphone-check.sh build` and `sign`. A fresh install, with all settings at their defaults
  (Portrait at Follow device).
- Host: the Apollo test host (Apollo 0.4.6 in windows-vm) over the LAN, bound with `APOLLO_HOST_BIND`.
- Marks: red marks with a label every 16 px over the desktop's top 96 px, from
  journal/2026-12-29-B148a-zoomed-clear-rows/marks.ps1.
- The steps are in `check.sh` beside this README.

## Upright

Measured on the 1179x2556 screenshot:

- Rows 0 to 176 are black behind the status bar.
- The desktop starts at row 177, with "top + 0" readable.
- The Windows taskbar is rows 2274 to 2321.
- The Keyboard toolbar starts at row 2322.
- Nothing covers the desktop.

Picture: top-and-bottom.jpg (the screen's top 340 rows and bottom 380 rows).

## Sideways and back

Turned sideways, the desktop fills the whole screen, with the Keyboard toolbar over it above the taskbar. B153 left
it like that on purpose. Turned upright again, the picture looks the same as the first upright picture.
Picture: sideways-and-back.jpg.

## Tried and failed

- At first the phone was held by another project's task, so the session waited.
- WebDriverAgent stopped answering in the middle of the check, so the first turn did nothing. `ui-15.sh lumen-T196 up`
  started it again, but then it had no session, so `turn` failed with "unknown command" until a POST to /session made
  one. `check.sh turn` now does that itself; this was added after the run and not tried on the phone.

## Not verified

- iPhones with a notch, or without a Dynamic Island, and iPad (B153 lists these too; no such device here).
- Touch positions with the picture moved, on iOS.
- The Dynamic Island itself is not drawn in the screenshots. It lies inside the black rows; this is reasoned, not seen.

## Left in place

- lumen stays installed on the test iPhone, with the Apollo test host saved. Its pairing was removed on the Host.
- The marks script and its scheduled task are deleted from the VM. windows-vm is stopped. The phone's lock is given back.
