# R3: mobile build path

Wrote `docs/mobile.md`: Android = Gradle project + cargo-ndk + winit GameActivity; iOS = xcodegen + thin Swift
host + Rust staticlib. Decoders: NDK MediaCodec (`ndk` crate), VideoToolbox (`objc2-*`). Queued F26-F34.

Found: this Linux box has the Android SDK/NDK 28 and rust mobile targets; `mba` has Rust but no Xcode
(only Command Line Tools), against the brief's "Xcode 26".

**Not verified**
- No command in docs/mobile.md was run (no build of a mobile app exists yet); they are the planned ones.
- winit 0.30 claims (GameActivity IME via set_ime_allowed; no usable IME on iOS) come from memory, not from
  reading winit's source or a device.
- cargo-apk/xbuild maintenance state is from memory; no network look.
- Xcode version on mba: only found that none is installed.
