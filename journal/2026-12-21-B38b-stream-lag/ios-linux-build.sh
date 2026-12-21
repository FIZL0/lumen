#!/usr/bin/env bash
# Builds lumen's unsigned IPA on Linux, for B38b's measurements on the iPhone 15 Pro while the Mac is off.
# Not how lumen ships: ios/project.yml and Xcode do that. Reuses the Info.plist of an IPA built before.
#
# Usage: ios-linux-build.sh OLD_IPA OUT_IPA [WORK_DIR]
#   SWIFT_TOOLCHAIN  a swift.org toolchain (default: the newest under ~/.local/share/swift)
#   IOS_SDK          an iPhoneOS SDK (default: the newest under ~/.local/share/ios-sdk)
#   INFO_PLIST       an Info.plist to use in place of OLD_IPA's
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
old="$(readlink -f "$1")"; out="$(readlink -m "$2")"; work="$(readlink -m "${3:-$root/target/ios-linux}")"
tc="${SWIFT_TOOLCHAIN:-$(ls -d "$HOME"/.local/share/swift/swift-* | sort -V | tail -1)}"
sdk="${IOS_SDK:-$(ls -d "$HOME"/.local/share/ios-sdk/*.sdk | sort -V | tail -1)}"
lld="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld64.lld"
[ -x "$lld" ] || lld="$(command -v ld64.lld)"
target=arm64-apple-ios17.0
mkdir -p "$work/lib" "$work/res"
cd "$root"
# SDKROOT: without it ring's C build looks for xcrun.
SDKROOT="$sdk" CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar \
  CFLAGS_aarch64_apple_ios="-isysroot $sdk" \
  cargo rustc --locked -p lumen-app --lib --no-default-features --features ios-tls \
  --target aarch64-apple-ios --release --crate-type staticlib
ln -sfn /usr/lib/libncursesw.so.6 "$work/lib/libncurses.so.6"
cp -rT "$tc/usr/lib/swift/shims" "$work/res/shims"
ln -sfn "$tc/usr/lib/swift/clang" "$work/res/clang"
LD_LIBRARY_PATH="$work/lib" "$tc/usr/bin/swiftc" -O -wmo -swift-version 5 -runtime-compatibility-version none \
  -target "$target" -sdk "$sdk" -resource-dir "$work/res" -I "$work/res/shims" -module-cache-path "$work/modules" \
  -import-objc-header ios/Sources/Lumen-Bridging-Header.h -module-name Lumen -c ios/Sources/*.swift -o "$work/host.o"
# `#available` calls this; Xcode takes it from compiler-rt, which Linux clang lacks for iOS.
cat >"$work/availability.c" <<'C'
#include <stdint.h>
extern int _availability_version_check(uint32_t count, void *versions);
struct v { uint32_t platform, version; };
int __isPlatformVersionAtLeast(uint32_t p, uint32_t a, uint32_t b, uint32_t c) {
  struct v want = {p, (a << 16) | (b << 8) | c};
  return _availability_version_check(1, &want);
}
int __isOSVersionAtLeast(int a, int b, int c) { return __isPlatformVersionAtLeast(2, a, b, c); }
C
clang -target "$target" -isysroot "$sdk" -O2 -c "$work/availability.c" -o "$work/availability.o"
app="$work/ipa/Payload/Lumen.app"
mkdir -p "$app"
frameworks=()
for f in UIKit Foundation Metal QuartzCore CoreGraphics CoreFoundation Security SystemConfiguration AudioToolbox \
  AVFoundation CoreAudio CoreMedia CoreVideo VideoToolbox; do frameworks+=(-framework "$f"); done
# SDK version 26.0: linked as 27, iOS 27 stops an app with no scene lifecycle at launch (B40).
clang -target "$target" -isysroot "$sdk" -fuse-ld=lld --ld-path="$lld" "$work/host.o" "$work/availability.o" \
  -L "$root/target/aarch64-apple-ios/release" -llumen_app -L "$sdk/usr/lib/swift" -Wl,-rpath,/usr/lib/swift \
  -Wl,-dead_strip -Wl,-platform_version,ios,17.0,26.0 "${frameworks[@]}" -lresolv -lobjc -liconv -o "$app/Lumen"
if [ -n "${INFO_PLIST:-}" ]; then cp "$INFO_PLIST" "$app/Info.plist"
else unzip -p "$old" Payload/Lumen.app/Info.plist >"$app/Info.plist"; fi
printf 'APPL????' >"$app/PkgInfo"
rm -f -- "$out"
(cd "$work/ipa" && zip -qr -X "$out" Payload)
echo "$out"
