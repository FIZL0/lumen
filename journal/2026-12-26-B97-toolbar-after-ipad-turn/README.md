# B97: the Keyboard toolbar stays behind an undocked or split Soft keyboard after an iPad turns (in progress)

No product code changed yet. The bug is not reproduced yet: the iOS Simulator was locked by lumen-F81a1.

Ready for the before run: `target/b97/Before.app` is main's code (fadf8d7) plus NSLog lines ("B97 ...") in
`KeyboardBridge.swift` for each keyboard notification, each report to Rust, and each change of the guide view's center
and bounds. Its source is `target/b97/before-logged.swift`. Built with
`IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator target/b97/Before.app`.

Guess to test, not proven: on a turn the guide view gets its new center before its new size, so the check "as wide as the
window" sees the old width and nothing is reported.

Next: iPad mini Simulator, undocked and split, turned both ways in a Stream with Before.app; read the log; fix; repeat.
