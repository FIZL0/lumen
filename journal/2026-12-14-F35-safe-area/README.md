# F35 safe area

Task F35 keeps the App shell's screens inside the phone's safe area, and lays the Host list out for a narrow portrait screen. Before this, the title of the Host list ran under the status bar on iOS, and the Host list's buttons ran off the right edge of a portrait phone.

## What changed

- `crates/lumen-app/src/shell/safe_area.rs` (new):
  - `from_content_rect` turns Android's content rectangle, in physical pixels, into egui `SafeAreaInsets` in points.
  - `platform_insets` reads the content rectangle on Android, through winit 0.30 `WindowExtAndroid::content_rect`. On other platforms it returns None.
  - `inside` runs a screen in a child Ui that is limited to `ctx.content_rect()`.
  - Unit tests for the inset maths.
- iOS: egui-winit 0.38 already reads `UIWindow.safeAreaInsets` on Resized, Focused and Occluded(false). The root Ui of egui still covers the whole viewport, which is why the title sat under the status bar. The fix is `inside`, which limits each screen to the safe area.
- `crates/lumen-app/src/shell/mod.rs`: `draw` sets the Android insets on the raw input, then wraps every screen in `safe_area::inside`.
- `crates/lumen-app/src/shell/ui/hosts.rs`, the Host list:
  - Below 560 points wide (`NARROW_WIDTH`) it uses a narrow layout. The margin is 12 instead of 24, and the header wraps.
  - Each row adds its buttons from the right first, and the name truncates. The route and address go on their own line under the name.
  - The address box is full width, with Pair and Add on the line below it.
  - Settings show the name above the controls, not in a grid.
  - The whole list is in a vertical ScrollArea.
  - The wide (desktop) layout is unchanged, except that names and details now truncate instead of running on.
- Tests in `hosts.rs`:
  - `host_list_fits_a_portrait_phone` and `settings_fit_a_portrait_phone` lay the screen out headless in egui, on a 393 x 852 screen with a 59 pt top inset and a 34 pt bottom inset. They assert that every widget rect is inside the safe area.
  - Forcing the wide layout makes the Host list test fail (a widget reached x=476 on a 393 wide screen). So the test catches the original bug.

## Checks run

- `cargo test -p lumen-app` (lib) passes.
- `cargo clippy -p lumen-app --all-targets` is clean.
- `cargo check -p lumen-app --lib --no-default-features --target aarch64-apple-ios` passes.
- `cargo check -p lumen-app --lib --no-default-features --target aarch64-linux-android` passes, with the NDK 29 clang.

## Hiccups / what failed

- The brief's main check was an iOS Simulator screenshot, run on mba over ssh. The Mac answered once. The code was copied to `~/scratch-lumen-F35` on mba, xcodegen made the project, and an `xcodebuild` for `iphonesimulator` was started under `nohup caffeinate`.
- The Mac then went to sleep and ssh timed out on every retry, for about 30 minutes. The build never reported back.
- `~/scratch-lumen-F35` is left on mba. It could not be deleted while the Mac was asleep. Delete it on mba once it is awake.

## Not verified

- The Simulator or iPhone screenshot. The Mac was asleep, so the layout is checked only by the headless tests.
- Android on a device or an emulator. With edge-to-edge drawing and targetSdk 35 or later, the content rectangle may be the whole window and give no insets. Cutouts are not in the content rectangle, so a notch is not covered by these insets.
- A rotation may use an old content rectangle for one frame.
