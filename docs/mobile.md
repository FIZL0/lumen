# Shipping lumen on iOS and Android

Research for R3. One recommended path per platform, written from the repo as it is (F10 desktop milestone
landed) and from what this machine and `mba` have. Nothing here was built: commands are the planned ones, and
"Not verified" in `journal/2026-12-11-R3-mobile-build-path/` says which.

## What exists today

- `lumen-app` builds as a library plus the `lumen` binary. Its window code (`shell/`, winit 0.30 + wgpu 30 +
  egui 0.38) compiles for desktop, Android and iOS; the Host list, pairing, `session` (RTSP, control, video,
  audio, input) and `config` are shared with the phones.
- `lumen-decode::open` already picks `videotoolbox::VideoToolboxDecoder` on Apple and
  `mediacodec::MediaCodecDecoder` on Android. The VideoToolbox one decodes H.264 and HEVC into
  `CVPixelBuffer`s and downloads them to the CPU; VideoToolbox also decodes AV1 where the hardware has it (A17 Pro / M3 and later). MediaCodec now decodes H.264, HEVC and AV1 through the NDK `AMediaCodec` (ndk crate 0.9, features `media` and `api-level-29`) with byte-buffer output copied into `CpuFrame`s (NV12, P010 or I420, whatever the codec writes; it asks for NV12 at configure). On iOS there is no FFmpeg fallback, by design.
- `lumen-decode::annexb` now has the Annex B NAL splitter (`split_nals`) and parameter-set extraction
  (`parameter_sets`, giving VPS/SPS/PPS). The VideoToolbox backend calls it; MediaCodec does not need it, as it takes the Annex B access unit as it is. The AVCC
  length-prefix rewrite is in `lumen-decode::avcc`, and VideoToolbox's `send` uses it.
- `lumen-app` leaves `rustls`' ring provider out on iOS (ring needs the Apple SDK); `install_tls_provider`
  returns false there.
- `lumen-input` has the touch gesture map (`gestures.rs`) and the key type (`keys.rs`). `lumen-input::touch`
  now has the Trackpad mode recogniser (`Trackpad`), but it is not yet wired into lumen-app: no winit Touch
  events are fed to it. `lumen-app::mobile_keys` now holds the soft keyboard toggle state, the extra-keys row
  with sticky Ctrl/Shift/Alt/Super, and turns soft keyboard text into key chords, or UTF-8 text packets (`lumen_proto::input::text_packets`) for characters with no key. The Keyboard toolbar (the extra-keys row and the soft keyboard button, drawn with egui in `shell/overlay/extra_keys.rs`) and the soft keyboard glue (`shell/soft_keys.rs`) now exist for the phones.
- Rust targets installed on this Linux machine: `aarch64-linux-android`, `x86_64-linux-android`,
  `aarch64-apple-ios`. Android SDK at `~/Android/Sdk` (platform 36, build-tools 35 and 36, NDK 28.2.13676358,
  emulator, system images); Java 27 is on PATH; no Gradle, `cargo-apk`, `xbuild` or `xcodegen` installed.
- `mba` (macOS 15.8.3): Rust (`rustup`). Xcode 26.3 is installed at `/Applications/Xcode.app`, but `xcode-select`
  still points at the Command Line Tools. Set `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` before
  `xcodebuild`.

## Android: Gradle wrapper project around a Rust `cdylib` (recommended)

Why not `cargo-apk` or `xbuild`: `cargo-apk` is unmaintained and builds a `NativeActivity`, which has no
usable soft keyboard (the IME needs a `GameActivity`/Java view). `xbuild` is young and one-person. winit 0.30
supports both `android-native-activity` and `android-game-activity`; `GameActivity` is the one that delivers
text input from the soft keyboard (through `GameTextInput`), and it needs the Android Gradle plugin to pull the
`androidx.games:games-activity` AAR. So: a small Gradle project in `android/` that packages the Rust library
built by `cargo-ndk`.

Layout:

- `crates/lumen-app` declares only `crate-type = ["lib"]`; the Android build script asks for the cdylib with `cargo rustc --crate-type cdylib`. On Android winit always has
  `android-game-activity`, and `shell/mobile.rs` exports `#[no_mangle] fn android_main(app:
  winit::platform::android::activity::AndroidApp)`, which builds the event loop with
  `EventLoopBuilder::with_android_app` and calls the shared window code. The App shell in `shell/` is re-used
  rather than copied; it has no platform gate.
- `android/` holds `settings.gradle.kts`, `build.gradle.kts` (AGP 9.5.3), `app/build.gradle.kts`
  (applicationId `app.lumen`, minSdk 29 for `AMediaCodec` + `AHardwareBuffer` import, targetSdk and compileSdk 36,
  abiFilters `arm64-v8a` and `x86_64`, dependency `androidx.games:games-activity:4.4.0`, the version the
  android-activity 0.6 crate's C glue expects; no prefab), `AndroidManifest.xml` whose `MainActivity`
  (`android/app/src/main/java/app/lumen/MainActivity.java`, an empty subclass of
  `com.google.androidgamesdk.GameActivity`; Java rather than Kotlin, so the build needs no Kotlin plugin) has
  `android.app.lib_name` = `lumen_app`, and the Gradle wrapper pinned to Gradle 9.9.4 (it runs on this machine's
  Java 27; Gradle 8.x does not).

Build commands (Linux, this machine):

```sh
cargo install --locked cargo-ndk        # once
scripts/build-android.sh                # debug APK, both ABIs, Rust in release
scripts/build-android.sh --install      # also adb install; set ANDROID_SERIAL when several devices are attached
ABIS=x86_64 scripts/build-android.sh    # emulator only
```

The script finds `ANDROID_HOME` (default `~/Android/Sdk`) and the newest NDK under it itself, runs
`cargo ndk --platform 29 ... rustc -p lumen-app --lib --no-default-features --release --crate-type cdylib` into
`android/app/src/main/jniLibs` (git-ignored), then `./gradlew assembleDebug`. The APK is
`android/app/build/outputs/apk/debug/app-debug.apk`. `liblumen_app.so` links libc++ statically, so no
`libc++_shared.so` is packaged.

Android always uses GameActivity, so there is no `android` feature to pass. A plain `cargo check` for
`aarch64-linux-android` also needs the NDK clang in the environment, or ring's and GameActivity's C fail with
"failed to find tool aarch64-linux-android-clang": `CC_aarch64_linux_android`, `CXX_aarch64_linux_android` and
`AR_aarch64_linux_android` set to `aarch64-linux-android29-clang`, `aarch64-linux-android29-clang++` and
`llvm-ar` from `$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin`.

The emulator (`x86_64` system image already here) runs the debug APK for UI and touch checks; decoder checks
need a real phone, as the emulator's MediaCodec is a software codec. The hst34 image holds an old lumen 0.1.0 signed
with another key, so run `adb uninstall app.lumen` before the first `adb install`, and read the install's output. This desktop often has too little memory for windows-vm and the emulator together, and the runner's memory guard then ends the emulator. B154 ran the emulator on the T490 instead: copy the SDK's emulator, platform-tools and `system-images/android-34/default/x86_64` folders and the AVD's `config.ini` (2.6 GB, about two minutes), with the Apollo test host published on this desktop's LAN address by `APOLLO_HOST_BIND` (docs/test-host.md); a Stream works over it. `adb shell monkey` turns auto-rotate back on, so after starting lumen with it, run `adb shell settings put system accelerometer_rotation 0` and `adb shell settings put system user_rotation 1` (sideways; 3 is the other way).
Two-finger gestures can be sent with journal/2026-12-29-B148a-zoomed-clear-rows/pinch.sh (it needs adb root).

lumen logs to logcat under the tag `lumen`, at warn by default. For more, set the level without root and restart
lumen: `adb shell setprop debug.lumen.log debug` (or `info`, `trace`); clear it with
`adb shell setprop debug.lumen.log ""`. The property is lost at reboot. `LUMEN_LOG` in the environment still wins
where it can be set (iOS, through the Xcode scheme).

### MediaCodec into `lumen-decode`

Status: step (1), the byte-buffer path, is done (F29), and `scripts/mediacodec-emulator-check.sh` runs its tests on an emulator. Zero copy (2) remains its own task.

Use the NDK C API through the `ndk` crate (`ndk::media::media_codec`), not JNI: it is callable from the Rust
decode thread without attaching to the JVM. In `mediacodec.rs`:

- `open`: `MediaCodec::from_decoder_type("video/avc" | "video/hevc" | "video/av01")`, a `MediaFormat` with
  width/height from the config and `KEY_LOW_LATENCY=1` (API 30; ignore failure below) and `KEY_PRIORITY=0`.
  Configure with an `ANativeWindow` output when rendering through a Surface, or with none for byte-buffer
  output (see below).
- `send`: `dequeue_input_buffer` with a short timeout, copy the Annex B access unit (it already carries start
  codes and parameter sets, which is what MediaCodec expects), `queue_input_buffer` with `pts` in microseconds.
  A timeout maps to `DecodeError::Full`.
- `receive`: `dequeue_output_buffer`; handle `OutputFormatChanged` (rebuild `FrameFormat`, NV12 or P010) and
  `release_output_buffer`.
- Zero copy, in order of effort: **(1)** byte-buffer output → `CpuFrame` NV12/P010 → the existing wgpu
  uploader (works everywhere, ships first); **(2)** `ImageReader` with `USAGE_GPU_SAMPLED_IMAGE` →
  `AHardwareBuffer` → Vulkan `VK_ANDROID_external_memory_android_hardware_buffer` import in `lumen-render`.
  (2) needs a new `RawSurface::AHardwareBuffer(*mut c_void)` variant and `SurfaceKind::MediaCodec` is already
  there. wgpu 30 has no safe API for that import; it goes through `wgpu-hal` Vulkan, so (2) is its own task.
- Catch per-vendor quirks as Artemis does: read `ref/artemis/decoder-errata.txt` and `ref/artemis/app/src/main/
  java/**/MediaCodecHelper.java` for the list (low-latency vendor keys, `max-concurrent-instances`, which
  decoders need a reduced buffer count). Learn from it; write fresh.

### Android input and keyboard

- Touch: winit delivers `WindowEvent::Touch` (id, phase, position). A new `lumen-input::touch` module (pure
  Rust, testable offline with synthetic touch sequences) turns it into trackpad-style mouse moves, tap = left
  click, two-finger tap = right click, two-finger drag = scroll, long press = drag, and the `Gesture` values
  already in `gestures.rs`.
- Edge swipe (F43): a finger that comes down within 20 points of the left edge and moves 40 points right opens the
  edge menu on the Stream screen; a tap or drag from the edge is handed back to the trackpad.
- Soft keyboard: winit 0.30's `Window::set_ime_allowed(true/false)` shows/hides it on GameActivity. winit 0.30
  does not deliver `WindowEvent::Ime` on Android (it logs GameActivity's TextEvent as an unknown input event), so
  the shell reads `AndroidApp::text_input_state()` while the soft keyboard is shown and sends non-empty text
  that is not being composed through `MobileKeys::commit_text`. `WindowEvent::Ime(Commit)` still goes there
  for any platform that sends it. The keyboard button at the right end of the Keyboard toolbar opens it when
  it is hidden, and hides it when it is shown. Key events from soft keyboards are unreliable for non-printing keys
  (Esc, arrows, Ctrl): offer an extra-keys row (Esc, Tab, Ctrl, Shift, Alt, Super, arrows) as egui buttons
  that send `lumen-input::Key` events directly. Committed text goes to the Host as US-layout key presses for
  every character that has a key (`lumen-app::mobile_keys::char_key`, Shift added when needed), as Moonlight's
  clients do. Sunshine on Linux types UTF-8 text packets with Ctrl+Shift+U, hex, Enter, which an xterm shows
  as hex codes, so only characters with no key (accents, emoji, other scripts) go as UTF-8 text packets
  (`lumen_proto::input::text_packets`, the Host's UTF-8 text input packet, see
  `ref/moonlight-common-c/src/InputStream.c` and `docs/protocol.md`). `lumen-app::mobile_keys` holds the
  row's sticky Ctrl/Shift/Alt/Super latches and the key chords that a latched modifier turns text into. The row is
  drawn as egui buttons in `shell/overlay/extra_keys.rs`.
- Hardware keyboards: winit reports `PhysicalKey::Code`, so the existing `shell/keys.rs` mapping applies
  unchanged. It already sits in the shared `shell/` module. Hide the soft keyboard when a hardware one is
  attached (`Configuration.keyboard`, check through `AndroidApp::config()`).
- Window insets: on resize for the IME, read `AndroidApp::content_rect()` and keep the video above the
  keyboard.

## iOS: a thin Swift host built with xcodegen, Rust as a static library (recommended)

Why not `cargo-xcode`/`cargo-mobile2`: they generate a project that treats Rust as the app and fights
Info.plist, launch screen, signing, entitlements, TestFlight. winit on iOS does not need Swift at all
(`UIApplicationMain` is called by winit), but a minimal Swift host keeps Xcode, signing and later App-Store
settings ordinary, and gives the future spot for `UIKeyInput` work (below). `xcodegen` generates the
`.xcodeproj` from a `project.yml`, so the project is a reviewable text file, not a binary blob.

Layout:

- `crates/lumen-app` declares only `crate-type = ["lib"]`, and the iOS build scripts ask for the staticlib with `cargo rustc --crate-type staticlib`; it has a C entry point
  `#[no_mangle] pub extern "C" fn lumen_main()` that builds the winit event loop and runs the shared window
  code (the same refactor as Android).
- `ios/project.yml` (xcodegen): one app target `Lumen`, bundle id `app.lumen`, iOS 17 deployment, a prebuild
  script that runs `cargo build`, links `liblumen_app.a` plus `Metal`, `QuartzCore`, `UIKit`, `VideoToolbox`,
  `CoreMedia`, `CoreVideo`, `AudioToolbox`.
- `ios/Sources/main.swift`: `lumen_main()` through a bridging header. (winit calls `UIApplicationMain` itself.)
- Scene lifecycle: iOS 27 stops an app linked against the iOS 27 SDK at launch unless it has a scene lifecycle, and winit 0.30 has none.
  So `ios/project.yml` has a `UIApplicationSceneManifest` naming `ios/Sources/SceneDelegate.swift`, which puts winit's window into the scene when
  the window becomes visible, and again if iOS connects a new scene later. It finds the window by winit's class name `WinitUIWindow`, so a winit
  upgrade must check that name (or drop the file once winit adopts scenes itself). The linked SDK version is therefore not pinned (B40).
- TLS: decided. iOS uses ring, the same provider as desktop, behind the cargo feature `ios-tls`. Xcode runs
  `ios/build-rust.sh` as its pre-build step, and that script builds with `--features ios-tls`. The `cargo build`
  lines below are for manual builds only. Without the feature, `install_tls_provider` returns false on iOS.

Build commands (on `mba`, once Xcode is installed there; Rust builds for `aarch64-apple-ios*` can also run on
this Linux box only as `cargo check`, as linking needs the SDK):

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
curl -L -o /tmp/xcodegen.zip https://github.com/yonaskolb/XcodeGen/releases/latest/download/xcodegen.zip && unzip /tmp/xcodegen.zip -d ~/xcodegen   # mba has no brew; binary at ~/xcodegen/xcodegen/bin/xcodegen
cd ios && xcodegen generate
cargo build -p lumen-app --lib --release --no-default-features --target aarch64-apple-ios-sim
cargo build -p lumen-app --lib --release --no-default-features --target aarch64-apple-ios   # for the device build
xcodebuild -project Lumen.xcodeproj -scheme Lumen -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' build
xcodebuild -project Lumen.xcodeproj -scheme Lumen -sdk iphoneos -destination 'generic/platform=iOS' -allowProvisioningUpdates build
```

Device runs need a signing team (a person's Apple ID in Xcode) and the phone attached; the Simulator needs
none.

### VideoToolbox into `lumen-decode`

Use `objc2-video-toolbox`, `objc2-core-media` and `objc2-core-video` (maintained, no hand-written `extern`
blocks), not FFmpeg's `videotoolbox` hwaccel, because iOS has no FFmpeg at all. In `videotoolbox.rs`:

- `open`: no session yet. The session needs the parameter sets, so create it on the first key frame:
  split the Annex B access unit into NAL units, pick SPS/PPS (H.264) or VPS/SPS/PPS (HEVC) and call
  `CMVideoFormatDescriptionCreateFromH264ParameterSets` / `...HEVCParameterSets`, then
  `VTDecompressionSessionCreate` with `kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange` (NV12, or
  `...420YpCbCr10BiPlanarVideoRange` for P010) and `kCVPixelBufferMetalCompatibilityKey`. For a 4:4:4 HEVC
  stream ask for the `444YpCbCr...` pair: VideoToolbox converts to what it is asked for, without an error (B106).
  A new `lumen-decode` helper `annexb::split_nals` (pure, unit-tested offline) serves both this and MediaCodec.
- `send`: rewrite start codes to 4-byte AVCC lengths, wrap in a `CMBlockBuffer` and `CMSampleBuffer`,
  `VTDecompressionSessionDecodeFrame` without `kVTDecodeFrame_EnableAsynchronousDecompression`: decoding is
  synchronous, because `lumen-app` calls `receive` right after `send` and expects the picture then; async
  would add a frame of latency. The output callback pushes `CVPixelBuffer`s onto a bounded queue that
  `receive` drains (full queue → `Full`).
- `receive`: `DecodedFrame::Gpu` with a `HardwareFrame` of kind `VideoToolbox` that owns the `CVPixelBuffer`.
  `RawSurface::CvPixelBuffer(*mut c_void)` now exists; the `lumen-render` zero-copy import is still to do.
  Planned: `lumen-render` imports it with
  `CVMetalTextureCacheCreateTextureFromImage` for the Y (`R8Unorm`) and CbCr (`Rg8Unorm`) planes through
  wgpu-hal's Metal backend; the same import works on macOS, so macOS gets the zero-copy path from the same
  task, and `HardwareFrame::download` (lock base address, copy planes) is the first, slower step.
- AV1 hardware decode exists only on A17 Pro / M3 and later: `VTIsHardwareDecodeSupported` decides, and
  failure returns `Unsupported` so the Host negotiation falls back to HEVC.

### iOS input and keyboard

- Touch: winit's `WindowEvent::Touch` as on Android, into the same `lumen-input::touch` module (one
  implementation, two platforms). Apple Pencil arrives as touch with `Force`; treat it as a finger.
- Soft keyboard: winit 0.30 on iOS has **no** working `set_ime_allowed` for a game-style view (it is a no-op
  for a plain `UIView`). Plan: a hidden `UITextField` subview, added in Swift (or `objc2-ui-kit`), made first
  responder to show the keyboard and resigned to hide it, whose delegate forwards `insertText:` /
  `deleteBackward` to Rust as callbacks. Built in `ios/Sources/KeyboardBridge.swift`: `lumen_soft_key_text(ptr,
  len)`, `lumen_soft_key_backspace()`, `lumen_soft_keyboard_height` (reports `keyboardWillChangeFrame` with its duration
  and curve, so the toolbar slides with the keyboard; B39), `lumen_set_soft_keyboard_hook` for Rust's
  show/hide request, `lumen_set_hardware_keys_hook` for the hardware keyboard request, `lumen_hardware_key` for each
  hardware key press, and `lumen_hardware_keys_lost` to let go of held keys (all in
  `crates/lumen-app/src/soft_keyboard.rs`).
  Same extra-keys row as Android: the egui Keyboard toolbar, one full-width row on top of the soft keyboard at the bottom of the Stream screen (B39), not an `inputAccessoryView`.
- Hardware keyboards: winit 0.30's iOS view has no `pressesBegan`, so `UIPress` never reaches Rust, and its
  `UIKeyInput` characters have `PhysicalKey::Unidentified`, so the `shell/keys.rs` mapping cannot use them. lumen
  does not use that path. Hardware keys arrive as text through the same hidden text field as the Soft keyboard:
  during a Stream the field keeps the focus, also with the Soft keyboard hidden, and an empty view stands in for
  the keyboard (`lumen_set_hardware_keys_hook`). First, the hidden field offers each key to Rust (`lumen_hardware_key`,
  from `pressesBegan` and `pressesEnded`; rules in `crates/lumen-app/src/hardware_keys.rs`). Keys that type nothing
  (Tab, arrows, Esc, F keys) and Ctrl chords go as key presses with releases, so Key combos work too. Letters stay text
  in the person's layout, also with Shift or Option. Command stays with iOS by default (Super): its shortcuts stay with iOS, and the Host gets no key of them. With Command key sends set to Ctrl, `HardwareKeys::set_command_sends_ctrl` takes Command and its chords as Ctrl does, and `lumen_takes_command` (exported from `crates/lumen-app/src/soft_keyboard.rs`) makes the hidden field's `canPerformAction` in `ios/Sources/KeyboardBridge.swift` refuse iOS's own Paste and the like during the Stream, so Cmd+V does not type the iPad's clipboard. Letting go of Command also releases keys pressed with it, in case iOS never reports their release. Globe is eaten by iOS.
  Tested in the Simulator: text, Return and Backspace arrive, and a held letter repeats as presses.
- Mouse/trackpad on iPad: `UIHoverGestureRecognizer`, `UIPointerInteraction`; winit gives `CursorMoved`. Pointer
  lock (`UIPointerLockState`) needs `prefersPointerLocked` on the view controller: this goes in the Swift host.

## What the agent can do without the Mac

Linux (this machine), done by an unattended task:

- Everything shared: `lumen-input::touch` gesture recogniser, Annex B NAL splitter, the key mapping move, the
  refactor of `desktop/` so a winit shell compiles for Android and iOS, `cargo check` for both mobile targets
  (`cargo check -p lumen-app --lib --target aarch64-linux-android --no-default-features`; iOS the same with
  `aarch64-apple-ios`; both already used as cross-checks).
- Android end to end except a real phone: Gradle project, `cargo ndk`, APK build, install and run on the
  emulator through `adb`, `adb logcat`, screenshots with `adb exec-out screencap`.
- Writing (not linking) the VideoToolbox code: it compiles for `aarch64-apple-ios` with `cargo check` if the
  crates build without the SDK (the `objc2-*` crates do).

Needs the Mac (`mba`, `ssh mba`):

- Linking, `xcodegen`, `xcodebuild`, the Simulator, VideoToolbox runtime tests. Install Xcode first (a person's
  Apple ID); until then `mba` can run only `cargo check`/tests for `aarch64-apple-darwin`.

Needs a person: a signing identity/provisioning profile; plugging in an iPhone or an Android phone for
decoder and latency checks; judging how touch feels.

## The Android phone as a shared tool

The Android phone on this desktop's USB is a shared tool, as the iPhone 15 Pro is (`runner.toml`,
`[run.tools.android]`). A task takes it with `--needs android`, and no two tasks drive it at once. Its check is
`scripts/android-tool.sh`, which only reads: it takes no lock and changes nothing on the phone. It uses adb from
`~/Android/Sdk/platform-tools` (or `ANDROID_HOME`), and it ignores emulators.

How a person attaches it, once:

1. Plug the phone into the desktop's USB.
2. On the phone, turn on Developer options and USB debugging.
3. Tap Allow on the phone when it asks whether to trust this desktop.

`~/Android/Sdk/platform-tools/adb devices` should then list the phone as `device`. Unplug and plug in again if it
says `offline`.

The check's exit codes, with the first output line:

- `0`: free. adb sees a real phone in `device` state, and line 1 names its model and serial.
- `69`: missing. Line 1 says why: no adb, no phone attached, not allowed yet (tap Allow on the phone), offline, or
  not ready.

The check never answers busy (75), because the runner keeps the lock itself. A task that finds the phone missing
runs `agent-runner wait-for android` and waits for a person to plug it in. `ANDROID_SERIAL` picks one phone when
more than one is attached.

The Android phone checks are in `docs/checks.md` (the Android phone group). They install with
`scripts/build-android.sh` and `adb install`, and stream to the Test host (`docs/test-host.md`, `TEST_HOST_BIND` for
the phone).

## Follow-up build tasks (queued)

Queued as F26 (1), F27 (2), F28 (3), F29 (4), F30 (5), F31 (6), F32 (7), F33 (8), F34 (9). Xcode is now
installed on `mba`.

In order; each names its own files so they can run in parallel where they do not share a file.

1. Shared shell refactor: move the winit app out of `desktop/` into a platform-agnostic `shell`, mobile
   `cfg` arms, `android_main` and `lumen_main` entry points, `cdylib`/`staticlib` crate types.
2. `lumen-input::touch`: touch-as-trackpad recogniser with synthetic-sequence tests.
3. `lumen-decode`: Annex B NAL splitter plus parameter-set extraction (shared by both backends).
4. MediaCodec backend, byte-buffer path first (Android).
5. VideoToolbox backend, `CVPixelBuffer` path with download (iOS and macOS).
6. Android Gradle project and `cargo ndk` script; emulator run.
7. iOS xcodegen project, Swift host, soft keyboard bridge; TLS provider for iOS. Waits on Xcode on `mba`.
8. Soft keyboard and extra-keys row (egui) for both platforms.
9. Zero-copy imports in `lumen-render`: `AHardwareBuffer` and `CVPixelBuffer`.
