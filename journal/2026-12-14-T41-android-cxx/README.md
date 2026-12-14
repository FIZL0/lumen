# T41: check-targets.sh sets the Android C++ compiler

The aarch64-linux-android step of `scripts/check-targets.sh` failed: android-activity's build script
looked for `aarch64-linux-android-clang++` on PATH, because the script set `CC_aarch64_linux_android` but
not `CXX_aarch64_linux_android`.

## What I did

- Added `CXX_aarch64_linux_android="$bin/aarch64-linux-android24-clang++"` beside the CC line.
- Ran `scripts/check-targets.sh` on this machine (host, iOS and Android checks); result below.

## Result

`scripts/check-targets.sh` exits 0 on this machine: the host, aarch64-apple-ios and aarch64-linux-android
checks all finish, and android-activity's build script now finds the NDK's clang++.

## Not verified

none
