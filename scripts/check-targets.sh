#!/usr/bin/env bash
# Host check plus the mobile cross-checks that CI used to run on macOS/Ubuntu runners.
# Runner's `build` step. Needs the aarch64-apple-ios and aarch64-linux-android rustup targets and an NDK
# (ANDROID_NDK_HOME, else the newest under ~/Android/Sdk/ndk).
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
