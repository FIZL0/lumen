# F31: Android Gradle project and cargo-ndk build script

## What was done

- `android/`: a Gradle project that packages the Rust library as a GameActivity app. `MainActivity` is a Java
  subclass of `com.google.androidgamesdk.GameActivity` with `android.app.lib_name` = `lumen_app`; applicationId
  `app.lumen`, minSdk 29, targetSdk and compileSdk 36, abiFilters `arm64-v8a` and `x86_64`.
- `scripts/build-android.sh`: runs `cargo ndk` to build `liblumen_app.so` for each ABI (Rust in release) into
  `android/app/src/main/jniLibs` (git-ignored), then `./gradlew assembleDebug`. `--install` also runs adb install.
  `ABIS=x86_64` builds for the emulator only.
- `docs/mobile.md`: the layout bullet and the build commands in the Android section now describe this.
- Installed cargo-ndk 4.1.2 on this machine.
- The Gradle wrapper was generated with a downloaded Gradle 9.9.4. Only 8.13 was in `~/.gradle`, and Gradle 8.x
  cannot run on Java 27.

## Check run

- `scripts/build-android.sh` built `liblumen_app.so` for arm64-v8a and x86_64, and `./gradlew assembleDebug`
  built the APK.
- `scripts/build-android.sh --install` installed it on the x86_64 emulator (AVD hst34, Android 14 / API 34,
  started headless with swiftshader).
- `am start` cold-launched the app in about 1 s. Logcat shows GameActivity loading `liblumen_app.so` and
  `android_main` running, with no crash.
- The screenshot below shows the Host list drawn by the Rust shell. It even listed a Host found on the LAN.

![Host list on the emulator](emulator-host-list.png)

## What failed on the way

- The first `MainActivity` imported `com.google.androidx.gamesdk.GameActivity`. The AAR's class is
  `com.google.androidgamesdk.GameActivity`.
- A second emulator (another session's, emulator-5570) appeared during the run, so adb needed
  `-s emulator-5554` / `ANDROID_SERIAL`.

## Seen but not this task

- winit logs "TODO: handle Android InsetsChanged notification", and the top Host row sits right under the
  status bar.
- The soft keyboard and touch are later tasks (F33 and the touch wiring).

## Not verified

- A real Android phone: none is attached, so the arm64-v8a library was built but not run.
- A release or signed APK: only the debug APK was built, as asked.
- Streaming from a Host on the emulator: the emulator's MediaCodec is software, and MediaCodec decoding is
  another task.
