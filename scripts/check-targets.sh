#!/usr/bin/env bash
# Host check plus the mobile and desktop cross-checks that CI used to run on macOS/Ubuntu runners.
# Runner's `build` step. Needs the aarch64-apple-ios, aarch64-linux-android, x86_64-pc-windows-gnu and
# aarch64-apple-darwin rustup targets, an NDK (ANDROID_NDK_HOME, else the newest under ~/Android/Sdk/ndk),
# MinGW-w64 (x86_64-w64-mingw32-gcc) and an Apple SDK for ring's C on macOS (MACOS_SDK, else IOS_SDK, else
# the newest under ~/.local/share/ios-sdk: ring only needs its base headers, so the iPhoneOS SDK serves), and
# the host's FFmpeg development headers (found with pkg-config) for the desktop cross-checks' FFmpeg decoder.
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

# Desktop cross-checks, with default features, so the FFmpeg decoder (lumen-decode's `ffmpeg` feature) and its
# cfg(windows)/cfg(macos) arms are checked too. `cargo check` links nothing, so ffmpeg-sys-next only needs
# FFmpeg's headers for bindgen: FFMPEG_DIR points it at the host's (pkg-config), whose public headers are the
# same on every little-endian 64-bit target. The D3D SDK headers FFmpeg's hwcontext_d3d1x headers include are
# stubbed: MinGW's pull in windows.h and the x86 intrinsics, which bindgen turns into Rust that does not compile
# (__tile1024i_str); ffmpeg-sys-next's wrapper declares the few D3D types it needs itself.
# Windows: the GNU target, as MSVC's needs lib.exe and the Windows SDK for ring; no code here tests target_env.
# ffmpeg-sys-next reruns its build script only when FFMPEG_DIR's value changes, not when the headers do, so the
# directory is named after the FFmpeg version: an upgrade gives fresh bindings.
root="$(cd "$(dirname "$0")/.." && pwd)"
ffmpeg_ver="$(pkg-config --modversion libavcodec)" || { echo "no FFmpeg headers: install FFmpeg's development files" >&2; exit 1; }
ffmpeg_inc="$(pkg-config --variable=includedir libavcodec)"
ffmpeg_dir="${CARGO_TARGET_DIR:-$root/target}/check-targets-ffmpeg-$ffmpeg_ver"
mkdir -p "$ffmpeg_dir/include"
for lib in libavcodec libavdevice libavfilter libavformat libavutil libswresample libswscale; do
  if [ -d "$ffmpeg_inc/$lib" ]; then ln -sfn "$ffmpeg_inc/$lib" "$ffmpeg_dir/include/$lib"; fi
done
for stub in d3d11.h d3d12.h d3d12sdklayers.h d3d12video.h initguid.h; do
  echo "/* check-targets.sh stub: keeps bindgen off the Windows SDK headers */" > "$ffmpeg_dir/include/$stub"
done
export FFMPEG_DIR="$ffmpeg_dir"
echo "check-targets: x86_64-pc-windows-gnu" >&2
cargo check --locked --workspace --target x86_64-pc-windows-gnu
sdk="${MACOS_SDK:-${IOS_SDK:-$(ls -d "$HOME"/.local/share/ios-sdk/*.sdk 2>/dev/null | sort -V | tail -1)}}"
[ -d "$sdk" ] || { echo "no Apple SDK: set MACOS_SDK or IOS_SDK" >&2; exit 1; }
echo "check-targets: aarch64-apple-darwin" >&2
CC_aarch64_apple_darwin=clang \
AR_aarch64_apple_darwin=llvm-ar \
CFLAGS_aarch64_apple_darwin="-isysroot $sdk" \
BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_darwin="-isysroot $sdk" \
  cargo check --locked --workspace --target aarch64-apple-darwin
