# T32: iOS Soft keyboard at run time (F32's skipped check)

Task F32 did not check the Soft keyboard at run time. Nothing in the App shell called it until now. T32 ran that check on the iOS Simulator. It found a bug, fixed it, and the check then passed. The check covers the Address field in the Host list, and a Stream on the Simulator (see During a Stream).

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

## During a Stream

- The virtual test host (`scripts/test-host/up.sh` with `TEST_HOST_BIND=192.168.0.118`, this desktop's LAN address, and `TEST_HOST_LOG_LEVEL=debug`) is reachable from the Mac over the LAN. ufw only blocks Tailscale's 100.64/10 (`docs/iphone.md`), not 192.168/16.
- On the Mac's iPhone 17 Simulator: typed the test host's address with the Soft keyboard, tapped Pair, read the PIN off the screen and entered it with `scripts/test-host/pin.sh`. Paired. Connect.
- The first Stream crashed the app: SIGABRT in AudioToolbox `AURemoteIO::Start` (an RPC timeout, `_ReportRPCTimeout`), called from cpal's CoreAudio output, which lumen-audio's output thread opens (`lumen_audio::output::open_device`). Turned audio off (`audio = false` in the Simulator app's lumen.toml) to go on. Filed as a follow-up (B12).
- With audio off, the Stream showed the test host's desktop (xterm, xclock). The Keyboard toolbar's button (top right) showed the Soft keyboard; the extra-keys row appeared and the toolbar wrapped to two lines, so the button moved to the second line. Typing "lumen typed" reached the Host. Tapping the button again hid the keyboard. A one-run XCUITest did this (`StreamUITests.swift`, kept in this folder), because the app goes to the background when each UI test run ends, which ends the Stream.
- What the Host's xterm showed: one line per character with its hex code ("6c", "75", "6d", … "64": the UTF-8 of "lumen typed"), each followed by Enter, so the xterm ran them as commands ("sh: 1: 6c: not found"). The Soft keyboard sends committed text as Unicode text packets (F33's choice), and Sunshine on Linux types Unicode text as Ctrl+Shift+U, the hex code, then Enter or Space (the IBus way), which an xterm does not understand. So the bridge works end to end, but plain letters typed on a phone are not usable in such apps on a Linux Host. Filed as a follow-up (B11).
- Picture: ![Stream on the iOS Simulator: before, keyboard shown, after typing, hidden again](stream-keyboard-sim.png)

## Not verified

- A real iPhone. The iPhone 15 Pro's dev profile covers `com.ryha.*` only, not `app.lumen`. Only the Simulator was used.
- The Return key from the Soft keyboard into the Address field. The test did not press it.
- The black screen on the Linux x86sim Simulator. Not looked into; not part of this task.
- The `lumen` app stays installed on the desktop iOS Simulator (x86sim device "ifizbox"). Its tool has no uninstall command.
- Audio during a Stream on iOS (it crashed in the Simulator, see the follow-up).
- What a Windows (Apollo) Host does with the text packets: it should type Unicode directly, but agents may not start the Windows VM.
