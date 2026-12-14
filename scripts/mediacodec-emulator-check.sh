#!/usr/bin/env bash
# Runs lumen-decode's MediaCodec tests (crates/lumen-decode/tests/mediacodec_sample.rs) on an Android
# emulator: builds the test binary for x86_64-linux-android, boots the AVD headless and read-only
# (the AVD is not changed), pushes the binary and the H.264 sample, runs them, stops the emulator.
#   scripts/mediacodec-emulator-check.sh            # AVD from $AVD, else the first `emulator -list-avds`
# With a device already attached (ANDROID_SERIAL set), it uses that one and boots nothing.
# Needs the x86_64-linux-android rustup target, an NDK and an x86_64 system image.
set -euo pipefail
sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
ndk="${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* 2>/dev/null | sort -V | tail -1)}"
[ -d "$ndk" ] || { echo "no Android NDK: set ANDROID_NDK_HOME" >&2; exit 1; }
adb="$sdk/platform-tools/adb"
cd "$(dirname "$0")/.."

export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android29-clang"
bin=$(cargo test --locked -p lumen-decode --target x86_64-linux-android --test mediacodec_sample \
    --no-run --message-format=json 2>/dev/null |
    sed -n 's/.*"executable":"\([^"]*mediacodec_sample[^"]*\)".*/\1/p' | tail -1)
[ -n "$bin" ] || { echo "building the test binary failed" >&2; exit 1; }

emu_pid=""
if [ -z "${ANDROID_SERIAL:-}" ]; then
    avd="${AVD:-$("$sdk/emulator/emulator" -list-avds | head -1)}"
    [ -n "$avd" ] || { echo "no AVD: create one or set AVD" >&2; exit 1; }
    "$sdk/emulator/emulator" -avd "$avd" -read-only -no-window -no-audio -no-snapshot -no-boot-anim \
        -gpu swiftshader_indirect -port 5584 >/dev/null 2>&1 &
    emu_pid=$!
    # Wait for it to exit, so a second run finds the port free.
    trap 'kill "$emu_pid" 2>/dev/null; wait "$emu_pid" 2>/dev/null || true' EXIT
    export ANDROID_SERIAL=emulator-5584
    timeout 300 "$adb" wait-for-device shell \
        'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 2; done'
fi

"$adb" push "$bin" /data/local/tmp/lumen-mediacodec-test >/dev/null
"$adb" push tests/fixtures/video/quadrants-420.h264 /data/local/tmp/ >/dev/null
timeout 120 "$adb" shell 'cd /data/local/tmp && chmod +x lumen-mediacodec-test &&
    LUMEN_FIXTURES=/data/local/tmp ./lumen-mediacodec-test --test-threads=1 --nocapture'
