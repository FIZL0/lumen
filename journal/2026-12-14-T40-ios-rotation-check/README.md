# T40 iOS landscape and turning check

## What I did
- Ran the check T34 skipped: landscape, and turning the phone while lumen runs, on the iOS Simulator (iPhone 17 Pro, iOS 26.3) on mba over ssh.
- mba was asleep and ssh timed out at first. It answered after about a minute of retries. Ran `caffeinate` there for the session and stopped it afterwards.
- Used the lumen build already installed from the scratch copy ~/scratch-lumen-F35 (built 2026-12-14 02:32). Its crates/lumen-app/src/shell/safe_area.rs is identical (same md5) to main's, and later main commits to the App shell touch only Android keyboard and editor code.
- Osascript menu clicks could not turn the Simulator (see What failed first), so I used rotor/, a throwaway UI test project next to this README. It has project.yml for XcodeGen 2.49.1 (release binary, downloaded on mba), a stub host app "Rotor" and RotorUITests/RotateLumen.swift. The test launches app.lumen by bundle id, sets `XCUIDevice.shared.orientation` and saves XCUIScreen screenshots.
- Ran `xcodegen generate`, then `xcodebuild test -project Rotor.xcodeproj -scheme Rotor -destination id=<sim udid> CODE_SIGNING_ALLOWED=NO`. TEST SUCCEEDED in 24 s. The test has no assertions; the evidence is the saved screenshots and orientation values, which I checked by eye.
- XCUIScreen PNGs are stored in the portrait framebuffer with an orientation tag, so view them with `magick ... -auto-orient`. simctl screenshots are also always portrait.
- Cleanup: Rotor and its test runner uninstalled from the Simulator, device left in portrait, lumen not running, ~/scratch-t40 and /tmp shots deleted on mba.

## Result
- The device really turned. The test read orientations 1,3,1,4,3,1 (portrait, landscape left, portrait, landscape right, landscape left, portrait) after each step.
- rotation-sheet.png is a contact sheet of the six steps, upright:
  - 01 launch in portrait
  - 02 turned to landscape left while running
  - 03 turned back to portrait
  - 04 turned to landscape right
  - 05 lumen launched while the device was in landscape left
  - 06 turned to portrait
- In every step the Host list is upright and fits the screen.
- Portrait: the Host list sits below the status bar and Dynamic Island.
- Landscape (status bar hidden, as iOS does): the Host list is inset from both long sides, so nothing is under the Dynamic Island. The Host list is short and ends well above the home indicator, so the bottom inset was not really tested.
- The relayout after each turn finished within the 2.5 s wait.
- The sideways first launch from T34 and R19 did not come back. Launch 05 was drawn upright in landscape, and launches in portrait were portrait.

## What failed first
- Simulator menu Device > Rotate Left and Device > Orientation > Landscape Left, clicked through osascript System Events, returned without error but did nothing. The Simulator had no device window (window count 0) because the Mac's screen is locked (CGSSessionScreenIsLocked), so the menu had no device to act on. Bringing the window forward through the Window menu did not help.

## Not verified
- A real iPhone: only the Simulator.
- Turning during a Stream: only the Host list was on screen, with no Host paired.
- The turn animation frames: screenshots were taken only after a 2.5 s wait.
- iPad.
- The bottom (home indicator) inset in landscape: no screen was long enough to reach it.
