#!/usr/bin/env bash
# Host check plus the mobile and desktop cross-checks that CI used to run on macOS/Ubuntu runners.
# Runner's `build` step. Needs the aarch64-apple-ios, aarch64-linux-android, x86_64-pc-windows-gnu and
# aarch64-apple-darwin rustup targets, an NDK (ANDROID_NDK_HOME, else the newest under ~/Android/Sdk/ndk),
# MinGW-w64 (x86_64-w64-mingw32-gcc) and an Apple SDK for ring's C on macOS (MACOS_SDK, else IOS_SDK, else
# the newest under ~/.local/share/ios-sdk: ring only needs its base headers, so the iPhoneOS SDK serves).
set -euo pipefail
cargo check --locked --workspace
cargo check --locked --workspace --target aarch64-apple-ios
ndk="${ANDROID_NDK_HOME:-$(ls -d "$HOME"/Android/Sdk/ndk/* 2>/dev/null | sort -V | tail -1)}"
[ -d "$ndk" ] || { echo "no Android NDK: set ANDROID_NDK_HOME" >&2; exit 1; }
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
CC_aarch64_linux_android="$bin/aarch64-linux-android24-clang" \
CXX_aarch64_linux_android="$bin/aarch64-linux-android24-clang++" \
AR_aarch64_linux_android="$bin/llvm-ar" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android24-clang" \
  cargo check --locked --workspace --target aarch64-linux-android

# Desktop cross-checks. --no-default-features leaves out FFmpeg (lumen-decode's `ffmpeg` feature), whose
# -sys crate needs the target's FFmpeg libraries; everything else, every cfg(windows)/cfg(macos) arm, is checked.
# Windows: the GNU target, as MSVC's needs lib.exe and the Windows SDK for ring; no code here tests target_env.
echo "check-targets: x86_64-pc-windows-gnu" >&2
cargo check --locked --workspace --no-default-features --target x86_64-pc-windows-gnu
sdk="${MACOS_SDK:-${IOS_SDK:-$(ls -d "$HOME"/.local/share/ios-sdk/*.sdk 2>/dev/null | sort -V | tail -1)}}"
[ -d "$sdk" ] || { echo "no Apple SDK: set MACOS_SDK or IOS_SDK" >&2; exit 1; }
echo "check-targets: aarch64-apple-darwin" >&2
CC_aarch64_apple_darwin=clang \
AR_aarch64_apple_darwin=llvm-ar \
CFLAGS_aarch64_apple_darwin="-isysroot $sdk" \
  cargo check --locked --workspace --no-default-features --target aarch64-apple-darwin
