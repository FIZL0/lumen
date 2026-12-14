# T34 F35's safe-area check in the iOS Simulator

## What I did
- ssh mba answered this time (MacBook Air, Xcode 26.3). xcode-select points at the Command Line Tools, so commands ran with DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer. xcodegen is not on PATH there; it is at ~/xcodegen/xcodegen/bin/xcodegen.
- Copied the current main (this branch, at 97e4403) with rsync to ~/scratch-lumen-F35 on mba (the folder F35 left), ran xcodegen, and built the Debug app for iphonesimulator with xcodebuild under caffeinate. BUILD SUCCEEDED.
- Installed and launched it with simctl on the booted iPhone 17 Pro Simulator (iOS 26), and took screenshots with `xcrun simctl io <device> screenshot`.

## Result: passes
- host-list-portrait.png: the Host list in portrait. The title "lumen" and Refresh sit below the status bar and the Dynamic Island. Each Host row's Pair button ends inside the right edge. The address box is full width, with Pair and Add on the line below. Settings is folded below. Nothing is under the status bar and nothing is cut off on the right. This is what F35's check asked for.

## What was odd
- host-list-first-launch-sideways.png: on the first launch, the Host list was drawn turned 90° (as in landscape) while Safari and Settings, opened afterwards, were portrait. The landscape layout itself kept clear of the Dynamic Island side. After a relaunch lumen came up in portrait, and it stayed portrait.
- I could not turn the Simulator over ssh: clicking Device > Orientation through osascript and the Cmd+Left shortcut changed nothing (Safari stayed portrait after "Landscape Left"). So I could not tell whether the sideways first launch was the Simulator's state left over from an earlier session or a lumen bug. Filed as a follow-up: R19.

## Not verified
- Landscape, and turning the phone while lumen runs: the Simulator could not be rotated from ssh (see above).
- Android cutouts and system bars: no emulator or device was used (F35's other open point).
- A real iPhone: only the Simulator.

## Left behind
- ~/scratch-lumen-F35 on mba (source copy and Xcode build folder, a few GB) is kept as a build cache; it is outside this worktree. The Simulator was already booted and is left booted; lumen is installed on it and closed.
