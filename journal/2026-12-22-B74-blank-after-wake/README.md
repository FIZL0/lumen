# B74: Android: lumen's window blank after the screen sleeps and wakes

## Bug and cause

F67 saw this on the emulator hst34 (API 34). The screen slept and woke with lumen in front. The App shell window then stayed blank until lumen was started again.

Android takes the native window away when the screen goes off. Winit reports this as `suspended`. Android gives a new window back on wake, in the same process. Winit reports this as `resumed`.

lumen dropped all of its window state on `suspended`. That included the GPU side: the wgpu device, the egui-wgpu renderer and the Stream presenter. On `resumed` it built new ones.

egui sends its font atlas texture only once. The new egui renderer never got it. Every frame after the return was drawn with 0 textures set. egui's meshes were skipped, so only lumen's background colour showed. A temporary log line in `draw.rs` confirmed this: after the new window, `textures_set=0` on every frame. The log line is removed.

The same thing happens on a plain Home and back, not only on screen sleep. Main is blank in that case too.

The fix is in `crates/lumen-app/src/shell/gpu.rs`:

- The Gpu keeps its instance and adapter.
- `Gpu::close_surface` drops only the surface, on `suspended`.
- `Gpu::reopen` makes a surface for the new window, with the same format. If the format is missing, it builds a whole new Gpu.

`window_open.rs` parks the Gpu in a new `LumenApp::kept_gpu` field in `shell/mod.rs`. It stays there from `suspended` until `resumed`. The presenter also keeps its picture, rotation and zoom.

## Why B15's check missed it

The B15 check is `scripts/android-reopen-check.sh`. It turns on Don't keep activities. So Home destroys the activity and the process. The second opening starts lumen from scratch, with a new egui context too.

It never tried the path where the process stays and only the window is taken away and given back.

T31 tried Home and back during a Stream. It saw the picture return. It did not see that nothing egui draws came back. It filed that as B14: the Keyboard toolbar not drawn over a Stream on Android. B14 is likely this same cause.

## Checks

All checks ran on the emulator hst34, headless, with swiftshader.

Host list, before the fix (main):

- Open lumen. Send KEYCODE_SLEEP, wait 5 s, send KEYCODE_WAKEUP, run `wm dismiss-keyguard`, then take a screenshot.
- The Host list before sleeping had a mean shade of 208/255.
- After waking it was 18/255. The background was blank.
- Home and back also gave 18. Blank.

Stream, before the fix (main), from the Test host (`scripts/test-host/up.sh`, paired from the emulator at 10.0.2.2:57989):

- After sleep and wake, the Stream picture came back and kept updating.
- The Keyboard toolbar that egui draws over it was gone. See `stream-main.png` below.

Host list, after the fix:

- After waking, the Host list is 208/255. That matches the value before sleeping.
- See `host-list-main-vs-fix.png`. It shows main before and after, and the fix before and after.
- Home and back give 209, and the Host list is drawn.

Stream, after the fix:

- The picture and the Keyboard toolbar are both back.
- The clock on the Host keeps moving. See `stream-fixed.png` below.

New script: `scripts/android-wake-check.sh OUT_DIR [SERIAL]`. It runs the Host list sleep and wake check. It passes after the fix.

B15's `scripts/android-reopen-check.sh` still passes after the fix. Its first run passed on a picture of the lock screen. The framework restart brings up the keyguard on this emulator. Its shade test (>= 8) does not tell the lock screen from lumen. The rerun used `adb shell locksettings set-disabled true`. The Host list was shown, and the check passed. The lock screen setting was put back afterwards.

`scripts/check-targets.sh` passed (every target compiles). The gate runs in `agent-runner done`.

The reopen check's lock-screen pass is a weakness of that script; filed as a follow-up.

### Host list: main before and after, fix before and after

![Host list on main before and after sleep, and with the fix before and after sleep](host-list-main-vs-fix.png)

### Stream on main, after wake (Keyboard toolbar missing)

![Stream on main after wake: picture is back, Keyboard toolbar is not drawn](stream-main.png)

### Stream with the fix, after wake

![Stream with the fix after wake: picture and Keyboard toolbar are both drawn](stream-fixed.png)

## Not verified

- F67's report said "frames decoded but none shown" during a Stream. That did not reproduce on main. In my run the Stream picture came back after wake. Only egui's overlay was missing. If the person still sees no picture after waking during a Stream, that is a different cause.
- A real Android phone. None is attached here. Only the x86_64 emulator with swiftshader was used.
- The fallback path, where the new surface lacks the old format and a whole new Gpu is built. It was not run. On the emulator the format was always there.
