# B70: lumen follows the phone's light mode (2026-12-21)

Result: fixed, and checked on the iPhone 15 Pro. Before the fix, lumen stayed dark when the phone was in light mode, both while it ran and after it was opened again. After the fix, lumen was light after the switch to light, dark after the switch back, and light when opened in light mode. It also followed a change made while lumen was in the back, and the Edge menu came up in its light look.

## Reproduced

The rig: iPhone 15 Pro (iOS 27.0.1). The build was made on Linux, as the Mac did not answer. The appearance was switched with WebDriverAgent (POST /wda/device/appearance, without a session in the path).

On main's code plus B71, before the fix: FAILED. lumen stayed dark after the switch to light while it ran, and after it was opened again in light mode. B71 does not touch the look. The picture is before.jpg: lumen opened with the phone dark; the phone switched to light while lumen runs; switched back to dark; lumen closed and opened again with the phone in light.

## Cause

winit 0.30's Window::theme returns None on iOS, and it sends no ThemeChanged there. Android is the same: always None. egui then stays dark.

## Fix

- New crates/lumen-app/src/shell/system_theme.rs.
- `of` gives the mode. On iOS it reads the window's view's UITraitCollection userInterfaceStyle. On Android it reads the night mode in GameActivity's `uiMode`. Elsewhere it is still winit's Window::theme.
- `watch` (iOS) registers for the trait's change and asks for a redraw.
- On a phone, shell/draw.rs asks for the mode at each frame.
- While lumen is in the back, a change asks for no redraw. iOS switches the mode to and fro for its app switcher pictures. Coming back redraws.
- On Android a configuration change comes as winit's ScaleFactorChanged, which now asks for a redraw.

## After the fix, on the iPhone

The same check: PASSED.

- Light after the switch, dark after the switch back, and light when opened in light mode (after.jpg).
- Light when the phone changed while lumen was in the back.
- The Edge menu in its light look.
- B71's app switch still works on this build (after-app-switch.jpg). The phone turned light while lumen was in the back, then lumen came to the front. The Edge menu was over a Stream in light mode, and the Stream was up 10 s after Home.
- The phone was put back to dark.
- The Android changes below came after these iPhone runs. On iOS they only rename the function that maps the mode.

## Tests

- `cargo test -p lumen-app system_theme`: 2 offline tests of the mapping.
- `scripts/check-targets.sh` compiles for every platform.

## Spec review

- Found that on Android, during a Stream, a change of mode asked for no redraw. Fixed.

## Android emulator

Android 14, x86_64, headless, with the same four steps (after-android-emulator.jpg).

- First try: FAILED while lumen ran. It opened in the right mode, but did not follow a switch. The redraw came, but android-activity's `AndroidApp::config` still had the old night mode: it is read from the asset manager as the change is announced.
- Reading `GameActivity_getUIMode` instead: PASSED. Light after the switch, dark after the switch back, and light when opened in light mode.
- main's code was not run on the emulator. That it stayed dark there is read from winit's code.

## What failed on the way

- The first try used a wrong WebDriverAgent address, so the phone never changed. Those pictures were thrown away.

## Not verified

- A real Android phone, and a switch during a Stream on Android.
- An iPad.
- The change iOS makes by itself at sunset. It is the same change to the app as the switch.
