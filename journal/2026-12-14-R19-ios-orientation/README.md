# R19 iOS first launch drawn sideways

## What I did
- Read ios/project.yml and ios/Sources/main.swift. Info.plist allows Portrait, LandscapeLeft and LandscapeRight on iPhone, so nothing in it forces landscape. main.swift only starts the Rust shell (winit 0.30.13 owns UIApplicationMain and the view controller). No code in the repo sets an orientation.
- On mba (iPhone 17 Pro Simulator, booted, lumen installed) I launched lumen with simctl: portrait, Host list upright inside the safe area (rot-ll2.png).
- Rotation over ssh: `osascript` System Events clicking Device > Orientation > Landscape Left in the Simulator app now returns the menu item without an error (earlier T34 attempt did not report that), but the simctl screenshot stayed 1206x2622 portrait with lumen portrait, so the click did not turn the Simulator (or simctl screenshots stay portrait; not told apart).
- Then mba stopped answering ssh (connection timed out, retried over a minute), so I could not try the Cmd+Left key code, a second rotation route, or a launch in landscape.

## Finding so far
- Likely cause (not proven): the Simulator was left in a landscape device orientation from an earlier session, and lumen's first launch followed it, while other apps opened later were portrait. Nothing in the project forces landscape. A relaunch being portrait fits a Simulator state or a first-frame size race, not a plist setting.

## Next idea
- When mba is back: rotate for real with an XCUITest (`XCUIDevice.shared.orientation = .landscapeLeft`) in a throwaway test target in the scratch copy ~/scratch-lumen-F35, or by Cmd+Left key code with the Simulator window frontmost, then take simctl screenshots in portrait, landscape and while turning. If the sideways first launch comes back, check the size winit reports at the first resize (crates/lumen-app/src/shell/safe_area.rs and the window size used at startup).

## Not verified
- Landscape launch, turning while running, and the sideways first launch: mba became unreachable by ssh and the one rotation route tried did not turn the Simulator.
- A real iPhone: only the Simulator.
