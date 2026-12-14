# B15: Android: lumen stays black when opened again after Android destroyed its activity

## What I did

- **Cause.** Found by reading winit 0.30.13 and android-activity 0.6.1, then confirmed on the emulator. GameActivity's
  native onDestroy (`android_native_app_glue.c`, `android_app_free`) blocks the Java UI thread until `android_main`
  returns. winit's Android event loop only logs "TODO: forward onDestroy notification to application" and keeps
  running, so `android_main` never returns and the UI thread waits for ever. The new activity that Android starts in
  the same process never gets going: black screen, no lumen log line. Even if `android_main` returned, winit refuses
  to build a second event loop in one process (`EventLoopError::RecreationAttempt`), so a second activity could not
  run the App shell anyway.
- **Reproduced on main (8a2699d)** on the AVD hst34 (Android 14, API 34, x86_64, headless, read-only, swiftshader),
  with the new `scripts/android-reopen-check.sh`. It turns on "Don't keep activities" (`always_finish_activities`),
  opens lumen, presses Home, opens lumen again, screenshots both openings, and turns the option off. Result on main:
  pid 12278 at the first opening, 12278 after Home, 12278 at the second opening; liblumen_app.so loaded 1 time;
  winit saw onDestroy 1 time. `FAIL: lumen did not start again for the second opening (black screen)`. The UI thread
  is stuck in GameActivity.onDestroy: the stack dump (`debuggerd -j`) of the main thread shows GameActivity.onDestroy
  calling native pthread_cond_wait.
  ![Before: second opening on main: black](before-main.png)
- **The check needed two workarounds.** `settings put global always_finish_activities 1` alone does not reach the
  activity manager (the Settings app also calls it directly, and adb cannot), so the script uses adb root and
  restarts the framework (stop, then start). The settings provider saves to disk a moment later, so the script waits
  3 s before the restart. Without the wait the setting came back as 0 and Home did not destroy the activity. One run
  reported "Home did not destroy the activity"; the script now detects that and fails with exit 2.
- **Fix.** `MainActivity.onDestroy` (`android/app/src/main/java/app/lumen/MainActivity.java`) ends the process
  (`android.os.Process.killProcess` on its own pid) before GameActivity's blocking onDestroy runs. The next time lumen
  is opened, Android starts a fresh process with a fresh `android_main` and event loop. Also, `android_main`
  (`crates/lumen-app/src/shell/mobile.rs`) now ends the process with `std::process::exit(0)` once the event loop has
  returned (it returns when it could not open a window or a GPU surface): winit cannot build a second event loop, so
  that process could never start the App shell again either. Not exercised on the emulator (no failing window).
- **Why not keep the event loop.** The old activity's `android_main` thread is bound to that activity's glue, winit
  gives the app no destroy event, and winit cannot make a second loop. Ending the process is the option the task named.
- **After.** The same script: pid 3603 at the first opening, none after Home, 3734 at the second opening;
  liblumen_app.so loaded 2 times. `PASS: lumen started again for the second opening`.
  ![After: second opening with the fix: the Host list](after-fix.png)
- **Option off.** With "Don't keep activities" off, open, Home, open again keeps the same process and draws the
  Host list (average pixel is lumen's grey #111113, not black). Back on the Host list does not close the activity
  (the process stays), so Back was not a destroy path here.
- **Why F35's check missed this.** F35 was the iOS safe-area task. Its check was an iOS Simulator screenshot; it never
  ran on Android or destroyed an activity. The bug was first seen in T31 (Android runtime check) and filed as B15.
- **Spec review** found three things, all fixed here. (1) The script passed on the library loading twice without
  looking at the screen: it now also measures the middle of the second screenshot with ImageMagick and fails when
  it is black (main's black screen: 0 of 255; the fixed Host list: 18). (2) Ending the process in onDestroy would
  also close lumen while it is in front when a configuration change the manifest did not list (locale, font scale)
  restarts the activity. The manifest's configChanges now lists all of them (locale, layoutDirection, fontScale,
  fontWeightAdjustment, colorMode, touchscreen, mcc, mnc, grammaticalGender). On the emulator, changing the font
  scale to 1.3 and back with lumen in front kept the same process and the Host list drawn. (3) The Javadoc named Back
  as a destroy path; it no longer does.
- **After the review**, the rebuilt APK on a fresh emulator: pid 3707 at the first opening, none after Home, 3834 at
  the second; library loaded 2 times; mean shade 18; `PASS`. The option was back at 0 afterwards.
- **Emulator.** It broke off once in the middle (adb lost it; its process ended outside this session). I restarted
  it and ran the after check on the fresh one. It was stopped at the end.

## Not verified

- A real Android phone: none attached; only the x86_64 emulator.
- Rotation and a locale change were not tried; configChanges lists both, and the font-scale change (same mechanism)
  was tried. `adb shell am kill` was not tried: it only kills a background process, which starts fresh anyway.
- A Stream open while Android destroys the activity: the process ends without telling the Host the Stream stopped;
  the Host notices when the connection times out. Not tried (needs a Host).
- Android killing the process in the background and reopening: not tried, but that was already a fresh process
  before this change.
