#!/usr/bin/env bash
# Build the Android app: liblumen_app.so for each ABI with cargo-ndk, then the APK with the Gradle wrapper.
#
#   scripts/build-android.sh                 # debug APK, arm64-v8a + x86_64, Rust in release
#   scripts/build-android.sh --install       # ... and adb install it on the attached device or emulator
#   ABIS="x86_64" scripts/build-android.sh   # one ABI only (the emulator), faster
#   RUST_PROFILE=debug scripts/build-android.sh
#
# Needs: the Android SDK (ANDROID_HOME, default ~/Android/Sdk) with an NDK (ANDROID_NDK_HOME, default the
# newest under $ANDROID_HOME/ndk), the Rust targets aarch64-linux-android / x86_64-linux-android,
# `cargo install --locked cargo-ndk`, and a JDK the Gradle wrapper runs on. See docs/mobile.md.
#
# The APK lands at android/app/build/outputs/apk/debug/app-debug.apk. With several devices attached, pick
# one for --install with ANDROID_SERIAL (e.g. emulator-5554).
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
install=0
for arg in "$@"; do
    case "$arg" in
        --install) install=1 ;;
        -h | --help)
            sed -n '2,15p' "$0"
            exit 0
            ;;
        *)
            echo "build-android.sh: unknown argument '$arg' (try --help)" >&2
            exit 2
            ;;
    esac
done

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
if [ ! -d "$ANDROID_HOME" ]; then
    echo "build-android.sh: no Android SDK at $ANDROID_HOME (set ANDROID_HOME)" >&2
    exit 1
fi
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    ndk="$(ls -d "$ANDROID_HOME"/ndk/*/ 2>/dev/null | sort -V | tail -n 1 || true)"
    if [ -z "$ndk" ]; then
        echo "build-android.sh: no NDK under $ANDROID_HOME/ndk (set ANDROID_NDK_HOME)" >&2
        exit 1
    fi
    export ANDROID_NDK_HOME="${ndk%/}"
fi

if ! cargo ndk --version >/dev/null 2>&1; then
    echo "build-android.sh: cargo-ndk is missing: cargo install --locked cargo-ndk" >&2
    exit 1
fi

abis="${ABIS:-arm64-v8a x86_64}"
profile="${RUST_PROFILE:-release}"
targets=()
for abi in $abis; do
    targets+=(-t "$abi")
done
profile_flag=(--release)
if [ "$profile" = "debug" ]; then
    profile_flag=()
fi

# Android's minSdk (android/app/build.gradle.kts) is 29; link against that platform level.
# No FFmpeg on Android (MediaCodec decodes there), hence --no-default-features.
# `cargo rustc --crate-type cdylib` builds only liblumen_app.so, not the iOS static library.
echo "build-android.sh: building liblumen_app.so for $abis ($profile)"
(
    cd "$repo"
    cargo ndk "${targets[@]}" --platform 29 -o android/app/src/main/jniLibs \
        rustc -p lumen-app --lib --locked --no-default-features "${profile_flag[@]}" --crate-type cdylib
)

# Gradle's abiFilters lists both ABIs; drop a stale .so of an ABI this run did not build, so the APK
# never ships a library older than the rest.
for dir in "$repo"/android/app/src/main/jniLibs/*/; do
    [ -d "$dir" ] || continue
    name="$(basename "$dir")"
    case " $abis " in
        *" $name "*) ;;
        *) rm -f "$dir/liblumen_app.so" ;;
    esac
done

echo "build-android.sh: building the APK"
(
    cd "$repo/android"
    ./gradlew --console=plain assembleDebug
)
apk="$repo/android/app/build/outputs/apk/debug/app-debug.apk"
echo "build-android.sh: $apk"

if [ "$install" = 1 ]; then
    adb="$ANDROID_HOME/platform-tools/adb"
    "$adb" install -r "$apk"
fi
