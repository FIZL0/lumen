# F26 mobile shell

Task F26 made the App shell one winit app for desktop, Android and iOS. Phones start the same window code as the desktop.

## What changed

- The winit app moved from `crates/lumen-app/src/desktop/` to `crates/lumen-app/src/shell/` with `git mv`. The contents are unchanged, except for the fixes listed below.
- `lib.rs` has `pub mod shell` on every platform. Before, it was cfg'd out on iOS and Android. `main.rs` calls `lumen_app::shell::run`.
- `shell::run` is the desktop entry. It uses `ConfigStore::platform`. The work is in `run_in(builder, store, connect)`, so a phone passes its own `EventLoopBuilder` and config store.
- New `shell/mobile.rs`:
  - `android_main(AndroidApp)` on Android. The config is read from `app.internal_data_path()`. The event loop is bound with `with_android_app`.
  - `extern "C" lumen_main()` on iOS. winit runs `UIApplicationMain` and never returns.
  - Both start logging (`LUMEN_LOG` level) and install the TLS provider. Android logs to logcat (tag `lumen`, through `paranoid-android`), because Android drops stderr; iOS logs to stderr (Xcode console). The spec review caught the first version, which sent Android logs to stderr.
- On Android only, `suspended` drops the window and surface. `resumed` opens a new one.
- `Cargo.toml`:
  - winit, wgpu, egui and lumen-render are plain dependencies on every target.
  - On Android, winit always has `android-game-activity`. There is no separate `android` cargo feature, as `docs/mobile.md` planned. The activity is needed for any Android build, and the check in this task runs without features.
  - On iOS only, egui-winit drops its `clipboard` default feature. arboard treats iOS as a Wayland or X11 system and fails to build (wayland-backend errors).
  - `[lib] crate-type = ["lib", "cdylib", "staticlib"]`.
- Fixed on the iOS Simulator, with F32 running: the device request used the wgpu default limits. The Simulator's Metal allows 15 inter-stage shader variables, and wgpu asks for 16. `Gpu::new` failed and the screen stayed black. The request now uses `Limits::default().or_worse_values_from(&adapter.limits())`.
- Fixed on phones: the window no longer starts at the fixed 1280x800 size. The egui screen filled only the top third of the phone.

## Mistake on the way

The first version put the shell dependencies after the `[target.'cfg(not(target_os = "ios"))'.dependencies]` header. iOS then had no winit. The dependencies are now above that header.

## Checks run

- `cargo check -p lumen-app --lib --no-default-features --target aarch64-apple-ios` passes on Linux.
- `cargo check -p lumen-app --lib --no-default-features --target aarch64-linux-android` passes when `CC_aarch64_linux_android`, `CXX_aarch64_linux_android` and `AR_aarch64_linux_android` point at the NDK 28.2.13676358 clang (`aarch64-linux-android29-clang`) and `llvm-ar`. Without them, ring's C and GameActivity's C fail with "failed to find tool aarch64-linux-android-clang". This was already true for ring before this task.
- `cargo clippy` is clean on the host, Android and iOS targets.
- `cargo test -p lumen-app` passes. The host test build takes about 80 s, because of the extra cdylib and staticlib.

## Not verified

- Android at run time. There is no APK yet (the Gradle project is F31), and there was no emulator run.
- The Android `suspended` and `resumed` surface cycle, including mid-Stream (the Stream keeps running and the new window should pick up its frames; not run).
- Logcat output on Android (no APK yet). The extra `cdylib` and `staticlib` crate types apply to every target (Cargo has no per-target crate types), so desktop builds also link them.
- The desktop window by hand. No behaviour change is intended. Only builds and tests ran.
- Pre-existing: `cargo fmt --all --check` reports a diff in `crates/lumen-audio/src/ring.rs`. This task did not touch that file.

## Follow-up

- F35: safe area and a narrow portrait layout for the Host list on phones.
