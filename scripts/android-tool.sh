#!/usr/bin/env bash
# The Android phone's shared-tool check, for agent-runner ([run.tools.android] in runner.toml).
# See docs/mobile.md, "The Android phone as a shared tool".
#
# Exit status, and the first output line:
#   0   free: adb sees a real phone (not an emulator) that has allowed USB debugging
#   69  missing: line 1 is why
# The runner keeps the lock itself (one task at a time), so this script never answers busy (75).
# It only reads: it takes no lock and changes nothing on the phone.
#
# Settings (environment):
#   ANDROID_HOME    the Android SDK, for platform-tools/adb (default ~/Android/Sdk; adb on PATH otherwise)
#   ANDROID_SERIAL  the phone to use, when more than one is attached (default: the first real phone)
set -uo pipefail

sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
adb="$sdk/platform-tools/adb"
[ -x "$adb" ] || adb="$(command -v adb 2>/dev/null || true)"
missing() { echo "$1"; exit 69; }
[ -n "$adb" ] || missing "no adb (Android SDK platform-tools) at $sdk/platform-tools or on PATH"

list="$(timeout 15 "$adb" devices 2>/dev/null | tail -n +2 | grep -v '^emulator-' | grep -v '^$')" ||
  list=""
if [ -n "${ANDROID_SERIAL:-}" ]; then
  list="$(printf '%s\n' "$list" | awk -v s="$ANDROID_SERIAL" '$1 == s')"
fi
[ -n "$list" ] || missing "no Android phone on adb: plug one into the desktop's USB with USB debugging on"

if printf '%s\n' "$list" | awk '$2 == "device"' | grep -q .; then
  serial="$(printf '%s\n' "$list" | awk '$2 == "device" {print $1; exit}')"
  model="$(timeout 10 "$adb" -s "$serial" shell getprop ro.product.model 2>/dev/null | tr -d '\r')"
  echo "free (${model:-Android phone} $serial)"
  exit 0
fi
case "$list" in
  *unauthorized*) missing "the Android phone has not allowed USB debugging from this desktop: tap Allow on its screen" ;;
  *offline*) missing "the Android phone is offline on adb: unplug it and plug it in again" ;;
  *) missing "the Android phone is not ready on adb: $(printf '%s' "$list" | head -n 1)" ;;
esac
