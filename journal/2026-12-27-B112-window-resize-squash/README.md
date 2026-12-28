# B112: a window resized by its bottom right corner left the picture squashed and cut off

Result: fixed. The fault was `UIRequiresFullScreen` in `ios/project.yml`. Taking it out exposed a second fault, in the safe area, which is fixed too. Nothing in `gpu.rs` or `ios/Sources/KeyboardBridge.swift` was at fault, though the task named them. The Simulator is not wholly to blame: lumen asked for the mode it happens in.

The "still broken after B97" line on the task was added automatically. B97's check was about the Keyboard toolbar during a turn in full screen, not about resizing.

No unit test: the fault is what iPadOS does with an Info.plist key.

## Setup

iPad mini (A20 Pro) Simulator, iPadOS 27.2. The build had temporary NSLog lines (window bounds, layer frame, drawable size). They are not committed.

## Before the fix

Main's code (fd7b31a). It failed on the first held drag, `x86sim drag 750,1150 623,500 --hold 1500 --ms 600`: `before.jpg` shows the text flat and wide, with the right side cut off. A second held drag did not change it. Opening lumen again mended it.

## Cause

`ios/project.yml` had `UIRequiresFullScreen: true` since the first iOS app (F32), with no reason noted. With that key, iPadOS does not resize the app. SpringBoard logs "No resizable app because com.ryha.lumen isn't resizable". It keeps telling lumen that its window is the whole screen (1158x756 or 756x1158 points). It turns the picture sideways when the window is flat, and scales the finished picture into the window.

After a held drag that scaling was left wrong. The log showed lumen's window, view, Metal layer and drawable all at 1158x756, as iPadOS had said. So lumen drew the right thing, and the system's scaling squashed it.

## Fix

- `ios/project.yml`: the key is gone. iPadOS gives lumen its window's real size, and lumen lays itself out in it.
- That exposed iPadOS's window controls (the three dots, top left). In a window smaller than the screen they lay over the Settings button. The new `crates/lumen-app/src/shell/window_controls.rs` asks iPadOS 26 for the safe area that also leaves out those controls (`UIView` `edgeInsetsForLayoutRegion`, with vertical corner adaptation). `crates/lumen-app/src/shell/safe_area.rs` widens its insets by that amount.
- This applies to iPads only. It is looked up by name, so an older iPadOS keeps the plain safe area. In full screen the top inset is as before.

## After the fix

The same kind of held drag passed 6 of 6. One, then five in a row between flat and upright: 661x486, 380x1035, 756x486, 375x855, 660x486 points. Each time the window, layer and drawable (at 2x) agreed. `after.jpg` shows the five.

The green window control makes the window full screen again. A Stream was resized with the corner too, and drew right.

## Not verified

- A real iPad.
- An iPad on iPadOS older than 26. Split View and Slide Over are now offered there, as the key no longer forbids them.

## Left in place

Nothing. See B111's journal, same session: the Simulator device and the Test host were removed there.
