#!/bin/sh
# Xcode's pre-build step: build liblumen_app.a for the SDK and configuration Xcode is building.
# Writes target/<rust target>/<debug|release>/liblumen_app.a in the workspace, where project.yml's
# LIBRARY_SEARCH_PATHS looks.
set -eu

export PATH="$HOME/.cargo/bin:$PATH"

case "${PLATFORM_NAME:-}" in
    iphonesimulator) target=aarch64-apple-ios-sim ;;
    iphoneos) target=aarch64-apple-ios ;;
    *)
        echo "error: build-rust.sh: unknown PLATFORM_NAME '${PLATFORM_NAME:-}'" >&2
        exit 1
        ;;
esac

profile_flag=--release
if [ "${CONFIGURATION:-Release}" = "Debug" ]; then
    profile_flag=
fi

workspace="$(cd "$(dirname "$0")/.." && pwd)"

# Xcode points SDKROOT at the iOS SDK; build scripts and proc macros, which run on the Mac, must link
# against the macOS SDK, so leave it to cc-rs and rustc to find each SDK with xcrun.
unset SDKROOT

# `cargo rustc --crate-type staticlib` builds only the static library (not the cdylib Android uses).
# No FFmpeg on iOS (VideoToolbox decodes there); `ios-tls` links rustls's ring provider.
exec cargo rustc --manifest-path "$workspace/Cargo.toml" -p lumen-app --lib \
    --no-default-features --features ios-tls \
    --target "$target" $profile_flag --crate-type staticlib
