# B17: Android launch crash, SIGSEGV at fault addr 0x30 in android_main

Fixed. A race at launch: lumen's event loop read GameActivity's editor before GameActivity had made it.

## Reproduced on main (before the fix)

- AVD hst34 (API 34, x86_64), headless, `-read-only -no-window -gpu swiftshader_indirect -port 5612`.
- The APK R20 used (`android/app/build/outputs/apk/debug/app-debug.apk`, built 03:46). It already holds B14's fix: its `liblumen_app.so` has the `nativeHandle` field lookup B14 added. So this is a different crash from B14's.
- A loop of `am force-stop app.lumen`, then `am start -n app.lumen/.MainActivity`, 3 to 4 s apart, logcat saved.
- **Result: it crashed 1 time in 35 starts**, the same way as in R20:
  `Fatal signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x30 in tid 2975 (android_main)`, `Cause: null pointer dereference`.
- I symbolised the tombstone with `llvm-addr2line` against the unstripped `target/x86_64-linux-android/release/liblumen_app.so` from the same build:
  `pthread_mutex_lock` <- `std::mutex::lock` <- `GameTextInput_getState` <- `GameActivityGlue::text_input_state` <- `AndroidApp::text_input_state` <- `soft_keys::take_typed` <- `LumenApp::about_to_wait` <- winit's event loop <- `android_main`.

## Cause

- GameActivity's native `onCreate` (`GameActivity.cpp`, `loadNativeCode_native`) calls `GameActivity_onCreate` first. android-activity starts the `android_main` thread there. Only after that call returns does it run `code->gameTextInput = GameTextInput_init(env, 0)`.
- lumen's first `about_to_wait` calls `soft_keys::take_typed` → `text_input_state()`. That reads `code->gameTextInput`. If the new thread gets there first, the pointer is still null, and `GameTextInput_getState` locks the mutex at offset 0x30 of the null pointer.
- The logcat timeline of the crash shows it: `android_app_entry called` at .305, the SIGSEGV at .306, and GameActivity's `onStart` only at .319.
- Why only sometimes: the window lasts only while the UI thread finishes `onCreate`. The new thread usually reaches its first loop later than that.

## Fix

- `game_activity::text_input_ready()`: true once the Java `GameActivity.nativeHandle` is set and `GameActivity_getTextInput` on it is not null.
  - Java sets `nativeHandle` from the return value of `initializeNativeCode`, after `GameTextInput_init` (checked with `javap` on games-activity 4.4.0).
  - The result is cached once true. The editor lives as long as the activity, and lumen's process ends with the activity (B15).
- `soft_keys::take_typed` reads and resets the editor only when `text_input_ready()` is true. Before that nothing can have been typed, so nothing is lost.

## After the fix

- The fixed APK, the same loop: **0 crashes in 36 starts**. Every start showed `Displayed app.lumen/.MainActivity`.
- That rate alone proves little for a 1-in-30 race, so I added a temporary probe build. It read a mode from a file in the app's data dir and read the editor at the very top of `android_main`, the earliest point possible. The probe is removed again.
  - `old` (unguarded read, as before the fix): **1 SIGSEGV, fault addr 0x30, in 10 starts**. The crash shows up even at the earliest point.
  - `new` (read only when `text_input_ready()`): **0 crashes in 30 starts. The guard said "not ready" 3 times**: the starts where the editor did not exist yet, which would have crashed before.
- A first probe version read the mode with a `getprop` subprocess. It found the editor always ready (10/10 old, 10/10 new, no crash): the subprocess took longer than the race window. So I moved to the file read.
- The clean fix (probe removed) builds for x86_64 with `scripts/build-android.sh`, with no warnings.

## Trouble on the way

- The emulator was ended by SIGKILL (exit 137) about every 5 to 6 minutes, from outside my session (nothing in journalctl). I restarted it between batches. For that reason the batches were short.

## Not verified

- A real Android phone: none attached. The race is in GameActivity's start order, not in the emulator, so a phone takes the same path. A fast phone may just hit it less often.
- arm64 build: only x86_64 was built and run here. The fix has no ABI-specific code.
