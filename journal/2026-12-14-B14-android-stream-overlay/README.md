# B14: Android draws nothing over the Stream (Keyboard toolbar, status overlay)

## What I did

- Built the APK for x86_64 with `ABIS=x86_64 scripts/build-android.sh`. Ran it on the AVD hst34 (Android 14, API 34).
- The emulator ran headless and read-only (`-read-only -no-window -gpu swiftshader_indirect`). B15 was using the same AVD on port 5590 at the same time and its emulator replaced mine there, so I ran mine on port 5596 (`-port 5596`). Stopped it at the end.
- First finding: main's build crashed at launch, with a SIGSEGV in `android_main` before any frame. Symbolised with `llvm-addr2line`, it pointed at `GameActivity_isSoftwareKeyboardVisible`, called from `soft_keys::take_platform_visibility` (added by B8). B8 passed `AndroidApp::activity_as_ptr()`, which is the Java activity object (a JNI global reference). The C call wants GameActivity's native struct. The home screen came up and lumen closed at once ([main-launch-crash.png](main-launch-crash.png)). I fixed this first, because nothing else could be checked without it.
- The test host on 57989 was in use by B15's Stream, so I started a second one: `TEST_HOST_PORT=58989 TEST_HOST_NAME=lumen-test-host-b14 scripts/test-host/up.sh`. Paired it with `TEST_HOST_PORT=58989 scripts/test-host/pin.sh <PIN>`. The emulator reaches it at 10.0.2.2:58989. Stopped it at the end with `down.sh`.
- Before the fix (main plus only the launch-crash fix): connecting gave a black Stream screen with no status overlay and no Keyboard toolbar. This is the bug T31 reported.
- Debug logging (removed again) showed that egui did lay out the overlays during the Stream: 14-17 shapes per frame, one draw job, and the toolbar at [351.6, 8] - [403.6, 52] points. Pixels per point were 2.625. The content rect was the whole window, [0,0] - [411.4, 914.3] points, with no insets.
- Experiment: I cleared the egui render pass to red during the Stream. The screen turned red, and a dark rounded corner of the toolbar peeked out just under the status bar at the top right. So the egui pass worked. The toolbar was drawn at 21-136 px, under the 128 px status bar.

## Cause

- GameActivity draws edge to edge. Its window is the whole 1080x2400 screen, and the status bar (128 px) and navigation bar (126 px) lie over it.
- winit 0.30 only hands over the content rectangle, which here is the whole window. So lumen's safe area on Android was zero.
- egui anchors the overlays to the safe area. The status overlay (top left, 8 points down) and the Keyboard toolbar (top right, 8 points down) therefore sat under the status bar. Taps there went to the system bar.
- The Host list drew its first lines under the status bar too, so its "lumen / Refresh" header was hidden. It looked fine, but it was not.
- iOS was fine because egui-winit fills iOS's safe area itself.

## Fix

- New Android-only module `crates/lumen-app/src/shell/game_activity.rs`. It finds GameActivity's native struct through the activity's static Java field `nativeHandle`. It reads that field over JNI from android-activity's activity reference, which `android_main` hands over once with `game_activity::set_app`. It then reads GameActivity's own window insets (system bars and display cutout) and the soft keyboard visibility, using its C API.
- Two dead ends, recorded so nobody tries them again:
  - ndk-context's context is the Application, not the activity. It gave a NoSuchFieldError on `android.app.Application`.
  - GameActivity 4.4.0's `getGameActivityNativeHandle()` returns the handle only after the native side is destroyed, and returns 0 while it is live. Its bytecode tests `isNativeDestroyed` the wrong way round, so it cannot be used.
- `safe_area.rs`: `with_bars` widens the content-rect insets by the bars' and cutout's insets, side by side. Two new unit tests: bars over an edge-to-edge window at 2.625, and the content rect and the bars taking the larger side.
- `soft_keys.rs`: B8's keyboard check now goes through the same module. This fixes the launch crash.
- `gpu.rs` and `extra_keys.rs`, the files the task named, needed no change. The GPU side and the Keyboard toolbar code were right.

## Check: before and after

- ![Stream on the emulator, before: black, no overlay, no toolbar](before-stream.png)
  Before the fix: the Stream is black, with no status overlay and no Keyboard toolbar.
- ![The egui pass cleared to red during the Stream](before-red-egui-pass.png)
  The egui pass cleared to red: the overlays are drawn, but the screen is red around them.
- ![The toolbar's lower edge under the status bar](before-toolbar-under-status-bar.png)
  The toolbar's lower edge shows just under the status bar at the top right.
- ![The Host list with its header](after-host-list.png)
  After the fix, the Host list starts below the status bar, and its header shows.
- ![The Keyboard toolbar over the Stream](after-stream-toolbar.png)
  After the fix, the Keyboard toolbar shows at the top right, below the status bar, over the Stream.
- ![The Soft keyboard and the extra-keys row](after-soft-keyboard.png)
  Tapping the toolbar's button brings up the Soft keyboard and the Extra-keys row.
- ![The Soft keyboard hidden again](after-back-key.png)
  The back key hides the Soft keyboard, and the toolbar goes back to its one button. This is B8's behaviour, and it now runs for the first time on Android.
- `cargo test -p lumen-app --lib safe_area`: 5 passed.

## Not verified

- A real Android phone. None is attached. Only the x86_64 emulator with swiftshader was used.
- Phones with a camera cutout in landscape were not tried. The cutout insets are read, but only the emulator's portrait top cutout was seen.
- The status overlay (the Stats overlay) was not seen on screen in the after check. It shows only until the first frame, and when stats are turned on. The first frame came fast this time. It uses the same anchoring as the toolbar, so it moves with it.
- Rotation to landscape on Android was not tried.
- Typing into the Host from the Soft keyboard over the Stream was not checked. The B13 delete-key bug is separate.
- Typing in the Address field doubled a character now and then on the emulator, for example "10.0.22.2" for "10.0.2.2". This happened when the text came from `adb shell input text`. It is likely the same text-state handling as B13, but I did not look into it.
