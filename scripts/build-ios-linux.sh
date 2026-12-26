#!/usr/bin/env bash
# Builds lumen's unsigned IPA (iphoneos, arm64, Release) on Linux, for live checks while the Mac is off.
# Not how lumen ships: ios/project.yml and Xcode do that. The Info.plist and the frameworks come from
# ios/project.yml, so the two builds stay alike. See docs/iphone.md.
#
# Usage: scripts/build-ios-linux.sh [OUT_IPA]   (default: target/ios-linux/Lumen.ipa)
#        scripts/build-ios-linux.sh --simulator [OUT_APP]   (default: target/ios-linux-sim/Lumen.app)
#   --simulator builds an arm64 app folder for the iOS Simulator, unsigned, instead of the phone's IPA.
#   scripts/iphone-check.sh build runs it when the Mac does not answer; scripts/iphone-check.sh sign signs its IPA.
#
# Settings (environment):
#   SWIFT_TOOLCHAIN  a swift.org toolchain for Linux (default: the newest under ~/.local/share/swift)
#   IOS_SDK          an iPhoneOS SDK folder (default: the newest under ~/.local/share/ios-sdk); with --simulator an
#                    iPhoneSimulator SDK folder (default: the newest under ~/.local/share/ios-sim-sdk; not in ios-sdk,
#                    where scripts/check-targets.sh takes the last SDK by name for the phone's and the Mac's checks)
#   IOS_BUNDLE_ID    the app's bundle id (default com.ryha.lumen, which the ad hoc profile covers)
#
# Exit status: 0 built; 69 when a tool it needs is missing (it names which); anything else is a failed build.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# What differs between the phone and the Simulator: the SDK, the target triple's end, Rust's target, the linker's
# platform name and the platform number that `#available` asks about.
if [ "${1:-}" = --simulator ]; then
  shift
  sim=1 work="$root/target/ios-linux-sim" sdk_name=iPhoneSimulator sdk_dir=ios-sim-sdk triple_end=-simulator
  rust_target=aarch64-apple-ios-sim link_platform=ios-simulator platform_number=7
  out="$(readlink -m "${1:-$work/Lumen.app}")"
  # The build replaces this folder, so it must be an app's.
  case "$out" in *.app) ;; *) echo "build-ios-linux.sh: OUT_APP must end in .app: $out" >&2; exit 2 ;; esac
else
  sim='' work="$root/target/ios-linux" sdk_name=iPhoneOS sdk_dir=ios-sdk triple_end=''
  rust_target=aarch64-apple-ios link_platform=ios platform_number=2
  out="$(readlink -m "${1:-$work/Lumen.ipa}")"
fi
bundle="${IOS_BUNDLE_ID:-com.ryha.lumen}"

missing() { echo "build-ios-linux.sh: $*" >&2; exit 69; }
# newest GLOB...: the highest version among the folders that exist
newest() { local d; for d in "$@"; do if [ -d "$d" ]; then echo "$d"; fi; done | sort -V | tail -1; }

tc="${SWIFT_TOOLCHAIN:-$(newest "$HOME"/.local/share/swift/swift-*)}"
[ -x "$tc/usr/bin/swiftc" ] || missing "no Swift toolchain (swift.org, for Linux) in ~/.local/share/swift; or set SWIFT_TOOLCHAIN"
sdk="${IOS_SDK:-$(newest "$HOME"/.local/share/"$sdk_dir/$sdk_name"*.sdk)}"
[ -f "$sdk/SDKSettings.json" ] || missing "no $sdk_name SDK in ~/.local/share/$sdk_dir; or set IOS_SDK"
for tool in cargo clang llvm-ar ld64.lld zip python3; do
  command -v "$tool" >/dev/null || missing "$tool is not on PATH"
done
python3 -c 'import yaml' 2>/dev/null || missing "python3 has no yaml module (PyYAML)"

app="$work/ipa/Payload/Lumen.app"
mkdir -p "$work/lib" "$work/res" "$app" "$(dirname "$out")"
cd "$root"

# The Info.plist as Xcode writes it (xcodegen's properties, the build settings filled in, the keys Xcode adds),
# then on standard output: the iOS version lumen runs from, the SDK's version, and the linker's flags.
python3 - ios/project.yml "$sdk/SDKSettings.json" "$bundle" "$app/Info.plist" "$sdk_name" >"$work/settings" <<'PY'
import json, plistlib, re, sys, yaml
spec_path, sdk_path, bundle, out, platform = sys.argv[1:]
spec = yaml.safe_load(open(spec_path))
target = spec["targets"]["Lumen"]
low = str(spec["options"]["deploymentTarget"]["iOS"])
sdk = json.load(open(sdk_path))["Version"]
settings = {"PRODUCT_MODULE_NAME": "Lumen"}
def fill(v):
    if isinstance(v, dict):
        return {k: fill(x) for k, x in v.items()}
    if isinstance(v, list):
        return [fill(x) for x in v]
    if isinstance(v, str):
        return re.sub(r"\$\((\w+)\)", lambda m: settings[m.group(1)], v)
    return v
info = {
    "CFBundleDevelopmentRegion": "en", "CFBundleExecutable": "Lumen", "CFBundleIdentifier": bundle,
    "CFBundleInfoDictionaryVersion": "6.0", "CFBundleName": "Lumen", "CFBundlePackageType": "APPL",
    "CFBundleSupportedPlatforms": [platform], "DTPlatformName": platform.lower(), "DTPlatformVersion": sdk,
    "DTSDKName": platform.lower() + sdk, "LSRequiresIPhoneOS": True, "MinimumOSVersion": low,
    "UIRequiredDeviceCapabilities": ["arm64"],
    "UIDeviceFamily": [int(n) for n in target["settings"]["base"]["TARGETED_DEVICE_FAMILY"].split(",")],
}
info.update(fill(target["info"]["properties"]))
# No actool on Linux to compile the asset catalog: the icon goes in as loose files (copied below).
info["CFBundleIcons"] = {"CFBundlePrimaryIcon": {"CFBundleIconFiles": ["AppIcon60x60"], "CFBundleIconName": "AppIcon"}}
with open(out, "wb") as f:
    plistlib.dump(info, f, fmt=plistlib.FMT_BINARY)
flags = []
for name in (d["sdk"] for d in target["dependencies"]):
    if name.endswith(".framework"):
        flags += ["-framework", name.removesuffix(".framework")]
    else:
        flags.append("-l" + name.removeprefix("lib").removesuffix(".tbd"))
print(low, sdk, *flags, sep="\n")
PY
mapfile -t settings <"$work/settings"
min_ios="${settings[0]}" sdk_version="${settings[1]}" link=("${settings[@]:2}")
target="arm64-apple-ios$min_ios$triple_end"

# SDKROOT: without it ring's C build looks for xcrun.
rust_env="${rust_target//-/_}"
env SDKROOT="$sdk" "CC_$rust_env=clang" "AR_$rust_env=llvm-ar" "CFLAGS_$rust_env=-isysroot $sdk" \
  cargo rustc --locked -p lumen-app --lib --no-default-features --features ios-tls \
  --target "$rust_target" --release --crate-type staticlib

# swift.org's toolchain is built for Ubuntu, which names ncurses without the w. Its resource folder holds
# Linux's standard library; the iOS one comes from the SDK, so swiftc gets a folder with only shims and clang.
[ ! -e /usr/lib/libncursesw.so.6 ] || ln -sfn /usr/lib/libncursesw.so.6 "$work/lib/libncurses.so.6"
cp -rT "$tc/usr/lib/swift/shims" "$work/res/shims"
ln -sfn "$tc/usr/lib/swift/clang" "$work/res/clang"
LD_LIBRARY_PATH="$work/lib" "$tc/usr/bin/swiftc" -O -wmo -swift-version 5 -runtime-compatibility-version none \
  -target "$target" -sdk "$sdk" -resource-dir "$work/res" -I "$work/res/shims" -module-cache-path "$work/modules" \
  -import-objc-header ios/Sources/Lumen-Bridging-Header.h -module-name Lumen -c ios/Sources/*.swift -o "$work/host.o"

# `#available` calls these; Xcode takes them from compiler-rt, which Linux's clang lacks for iOS.
cat >"$work/availability.c" <<C
#include <stdint.h>
struct version { uint32_t platform, version; };
extern int _availability_version_check(uint32_t count, struct version *versions);
int __isPlatformVersionAtLeast(uint32_t platform, uint32_t major, uint32_t minor, uint32_t patch) {
  struct version want = {platform, (major << 16) | (minor << 8) | patch};
  return _availability_version_check(1, &want);
}
int __isOSVersionAtLeast(int major, int minor, int patch) {
  return __isPlatformVersionAtLeast($platform_number, major, minor, patch);
}
C
clang -target "$target" -isysroot "$sdk" -O2 -c "$work/availability.c" -o "$work/availability.o"
clang -target "$target" -isysroot "$sdk" -fuse-ld=lld --ld-path="$(command -v ld64.lld)" \
  "$work/host.o" "$work/availability.o" -L "$root/target/$rust_target/release" -llumen_app \
  -L "$sdk/usr/lib/swift" -Wl,-rpath,/usr/lib/swift -Wl,-dead_strip \
  -Wl,-platform_version,"$link_platform","$min_ios","$sdk_version" "${link[@]}" -lobjc -liconv -o "$app/Lumen"
printf 'APPL????' >"$app/PkgInfo"
cp assets/icon/ios/AppIcon60x60@2x.png assets/icon/ios/AppIcon60x60@3x.png "$app/"
if [ -n "$sim" ]; then
  rm -rf -- "$out"
  cp -rT "$app" "$out"
  echo "built $out (iOS Simulator SDK $sdk_version, on Linux)"
  exit 0
fi
rm -f -- "$out"
(cd "$work/ipa" && zip -qr -X "$out" Payload)
echo "built $out (iOS SDK $sdk_version, on Linux)"
