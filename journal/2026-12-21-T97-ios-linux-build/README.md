# T97: the iPhone check builds the iOS app on Linux when the Mac is off

Done: `scripts/iphone-check.sh build` falls back to a Linux build when the Mac does not answer. The IPA it makes is for Live checks.

PHONE CHECK: passed (2026-12-21, T69): the Linux-built IPA ran the whole `iphone-check.sh all` on the iPhone 15 Pro. See journal/2026-12-21-T69-iphone-check-pass.

## What was done

- New `scripts/build-ios-linux.sh`. It builds lumen's unsigned IPA (iphoneos, arm64, Release) on Linux, into `target/ios-linux/Lumen.ipa` by default.
- `scripts/iphone-check.sh`: `build` checks for an ssh login to `mba` within 10 s. Without one, it runs `build-ios-linux.sh` and writes `target/iphone-check/build-linux.log`. `host` skips the reachability check from the Mac when the Mac does not answer, and says so.
- `docs/iphone.md` describes the Linux build, what it needs, and its settings.

## Decisions

- The Info.plist and the frameworks are read from `ios/project.yml`, not copied from an old IPA as `journal/2026-12-21-B38b-stream-lag/ios-linux-build.sh` did. So the two builds stay alike.
- The app links as the SDK's own version (27.1), not the 26.0 pin. This works since B40's scene lifecycle.
- Only an unreachable Mac falls back. A failed build on a Mac that answers still fails.

## Checked

- Mac off: ssh timed out. `scripts/iphone-check.sh build` fell back and built the IPA. `sign` signed it.
- Phone (T69, 2026-12-21, Mac still off): `IPHONE_ME=T69 TEST_HOST_BIND=<this desktop's LAN address> scripts/iphone-check.sh all` exited 0 with its PASS line on the first run, in 2 min 16 s, on the iPhone 15 Pro over the LAN. The host step passed with the Mac off, and the phone step passed.
- With no Swift toolchain or no iOS SDK in the default folders, `build-ios-linux.sh` exits 69 and names what is missing. The spec review found that it used to stop with no message; fixed. This machine's environment sets SWIFT_TOOLCHAIN and IOS_SDK, so a build with both unset was run too: it finds them and builds.

## Not verified

- The Mac path of the build and host steps after this change: the Mac did not answer, so those paths did not run.
