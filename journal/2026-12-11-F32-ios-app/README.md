# F32 iOS app

Task F32 added the iOS app: an xcodegen project, a small Swift host, a Soft keyboard bridge, and a TLS provider for iOS. The Rust code is the App shell from F26.

## What changed

- `ios/project.yml` (xcodegen 2.49.1):
  - One app target, `Lumen`. Bundle id `app.lumen`, iOS 17, arm64 only.
  - Debug builds use the cargo debug profile. Release builds use the release profile.
  - Links `-llumen_app` from `target/<rust target>/<profile>`.
  - Frameworks: UIKit, Metal, QuartzCore, VideoToolbox, AudioToolbox, AVFoundation, CoreMedia, CoreVideo, Security, SystemConfiguration and libresolv.
  - `NSLocalNetworkUsageDescription` and `NSBonjourServices` with `_nvstream._tcp`, so the app can find Hosts on the LAN.
- `ios/build-rust.sh` is the Xcode pre-build step. It runs `cargo rustc -p lumen-app --lib --no-default-features --features ios-tls --target aarch64-apple-ios` (or `-sim`) with `--crate-type staticlib`. It unsets `SDKROOT`, so host build scripts link for macOS.
- `ios/Sources/main.swift` installs the keyboard bridge and calls `lumen_main`.
- `ios/Sources/KeyboardBridge.swift` adds a 1x1 `UITextField` to the key window. The field is almost invisible. `becomeFirstResponder` shows the Soft keyboard, and `resignFirstResponder` hides it. Typed text goes to `lumen_soft_key_text` as UTF-8. Delete goes to `lumen_soft_key_backspace`. Return sends `"\n"`. The field stays empty.
- `ios/Sources/lumen.h` and the bridging header.
- `Sources/Info.plist` and `Lumen.xcodeproj` are made by xcodegen. They are git-ignored.
- Rust: new `crates/lumen-app/src/soft_keyboard.rs`.
  - A process-wide queue, with `push` and `drain`.
  - A waker that the App shell can set.
  - A show and hide hook that the platform registers. `set_visible` returns false when no hook is set.
  - The iOS C exports are `lumen_soft_key_text`, `lumen_soft_key_backspace` and `lumen_set_soft_keyboard_hook`.
  - Test: `crates/lumen-app/tests/soft_keyboard.rs`.
  - Nothing in the App shell calls this yet. The toggle button and the turning of keys into Host input are F33.
- TLS on iOS: the decision is ring, the same provider as desktop, behind a new cargo feature `ios-tls`. `build-rust.sh` turns that feature on. The other options were:
  - aws-lc-rs. It needs cmake and more C.
  - rustls-rustcrypto. It is alpha.
  - The `ios-tls` feature is off in the Linux iOS cross-check, because ring's C needs the Apple SDK. Without the feature, `install_tls_provider` returns false on iOS.

## Mac setup (mba)

- Xcode 26.3 is at `/Applications/Xcode.app`. `xcode-select` still points at the Command Line Tools, so the commands here set `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`.
- Added the rustup targets `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
- xcodegen is at `~/xcodegen` on mba.
- The work ran in `~/scratch-lumen-F32` on mba. That folder was deleted at the end.

## Checks run

- `xcodegen generate`, then `xcodebuild -project Lumen.xcodeproj -scheme Lumen -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' build` gives BUILD SUCCEEDED.
- The app ran on the iPhone 17 Simulator (iOS 26.3). The Host list shows and finds two Hosts on the LAN. A Simulator screenshot was looked at, not committed, as it shows the LAN addresses of the Hosts.

## Hiccups

- The Mac slept during a build and dropped ssh. The fix was to run `xcodebuild` under `nohup caffeinate`.
- An `rsync --delete` removed the xcodegen-made `Info.plist`. It is git-ignored and is made again by xcodegen.
- The first launch was black. The cause was the wgpu limits bug. It is fixed in the F26 App shell, see `journal/2026-12-11-F26-mobile-shell/`.

## Not verified

- A device build for `iphoneos`. It needs signing: a person's Apple ID and a profile for `app.lumen`.
- The Soft keyboard at run time. Nothing calls it until F33.
- Typing into a Host.
- The ring TLS handshake on iOS against a Host. The app only made a plain-HTTP serverinfo request. No Pairing was tried.
