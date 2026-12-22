# F65b: lumen's app icon on Android

## What was done

Added an adaptive launcher icon for Android, built from the square master at `assets/icon/lumen.svg`. The new `scripts/icons-android.sh` renders two layers per density: a background that is the violet starburst JPEG embedded in the master, and a foreground that is the master with that image removed, leaving the white bulb on a transparent background. The PNGs go in `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/` as `ic_launcher_background.png` and `ic_launcher_foreground.png`, sized at 108 dp per layer (108, 162, 216, 324 and 432 px). They are committed. `mipmap-anydpi-v26/ic_launcher.xml` and `ic_launcher_round.xml` define the adaptive icon, and the `application` element in `AndroidManifest.xml` points `android:icon` and `android:roundIcon` at them.

## Decisions

- minSdk is 29, which is at least 26, so there are no plain legacy mipmap PNGs. The task asked for them only when minSdk is below 26.
- The whole 1024 px master is drawn into the middle 72 dp of the 108 dp layer. This keeps the bulb in the same proportions as the iOS icon. Its farthest point, 306 px from the centre (about 22 dp), sits well inside the 33 dp safe radius.
- The starburst is mirrored into the outer 18 dp. Launchers show that band only while animating. Mirror seams appear there and are visible in `safe-circle.png`, but they lie outside the 72 dp viewport.
- No monochrome layer for themed icons. The task did not ask for one.

## Check

- `ABIS=x86_64 scripts/build-android.sh` built the APK (BUILD SUCCESSFUL).
- Installed on the Android 14 emulator (AVD hst34, headless). The app drawer shows the lumen icon with the whole bulb on the violet starburst (`emulator-app-drawer.png`).
- `safe-circle.png` composites both layers at xxxhdpi with the 66 dp safe circle (red) and the 72 dp viewport (yellow). The bulb lies entirely inside the circle.

## What failed

None.

**Not verified**

- The icon on a real Android phone's launcher. The shared Android phone was not used. The only mask seen was the emulator launcher's rounded square. The circle mask is covered only by the safe-circle overlay.
- The arm64 build. Only x86_64 was built.
