# T32: iOS Soft keyboard at run time (F32's skipped check)

Task F32 did not check the Soft keyboard at run time. Nothing in the App shell called it until now. T32 ran that check on the iOS Simulator. It found a bug, fixed it, and the check then passed. The check covers the Address field in the Host list. It does not cover a Stream.

## What I did

- Built the iOS app for the Simulator on the Mac (`ssh mba`, Xcode 26.3, xcodegen). The build used a copy of this branch in `~/scratch-lumen-T32`, Debug config. That folder was deleted at the end.
- Tried the iOS Simulator on this Linux desktop first (x86sim, driven through iFizBox's `tools/ui-sim.sh` under its lock). The app installed and launched, but the screen stayed black. The wgpu Metal drawing does not show there. Moved to the Mac's own Simulator.
- On the Mac, made a new iPhone 17 Simulator (iOS 26.3) called `lumen-T32`. It was deleted at the end. Ran a throwaway XCUITest. The test is kept here as `SoftKeyboardUITests.swift`. It was added as a `LumenUITests` target to a scratch copy of `ios/project.yml` only. Nothing was committed.
- The egui Address field is not in the accessibility tree. So the test taps it by coordinate (201, 263 points).
- The first run failed. The Address field took focus (it is outlined), but no Soft keyboard came up.
- The logs showed why. egui moves focus at the end of the frame where the tap lands. The text field sets `PlatformOutput::ime` in that frame. The App shell turns that into "show the Soft keyboard", but only in the next frame. Nothing drew that next frame on the phone, because no mouse was moving.
- Asking for a redraw from inside the frame did not help. winit on iOS drops a redraw that is requested while it is drawing.
- Fix:
  - `crates/lumen-app/src/shell/field_keys.rs`: `FieldKeyboard` now remembers the focused egui widget (`note_focus`, called after each frame). When focus changes, it wants one more frame. `take_frame_wanted` reports that, and `about_to_wait` calls `redraw`, outside the frame.
  - `crates/lumen-app/src/shell/mod.rs`: two small call sites for the above.
  - New unit test `a_focus_change_wants_one_more_frame`.
  - The same fix should help Android. Its egui text fields ask for the Soft keyboard through `set_ime_allowed`, from the same `PlatformOutput::ime`. Android was not run.
- With the fix, the UI test passes:
  - Tap the Address field. The Soft keyboard shows.
  - Type "host.example:47989". It appears in the field.
  - Six deletes leave "host.example".
  - Tap empty space. The Soft keyboard hides.
- Picture, cropped so no Host names or LAN addresses show:

![Soft keyboard on the iOS Simulator: shown, typed, after 6 deletes, hidden](soft-keyboard-sim.png)

## Not verified

- The Soft keyboard during a Stream, the Keyboard toolbar's toggle (`soft_keys`), and typing into a Host. A Stream needs a Host the Simulator can reach. The virtual test host (`scripts/test-host/`) runs on this desktop, and the Mac cannot reach it: ufw on this desktop blocks the test host's ports from other machines, the same block T4a hit (journal/2026-12-14-T4a-iphone-check-tailscale). The Linux Simulator, which could reach it, draws nothing (above). Agents must not start the Apollo VM or pair with the person's own Hosts. Left for a person, or for a run once the ufw rules from T4a are in.
- A real iPhone. The iPhone 15 Pro's dev profile covers `com.ryha.*` only, not `app.lumen`. Only the Simulator was used.
- The Return key from the Soft keyboard into the Address field. The test did not press it.
- The black screen on the Linux x86sim Simulator. Not looked into; not part of this task.
- The `lumen` app stays installed on the desktop iOS Simulator (x86sim device "ifizbox"). Its tool has no uninstall command.
