# B39: Keyboard toolbar in one row above the Soft keyboard (2026-12-21)

Done: on a phone, the Keyboard toolbar now sits right above the Soft keyboard, in one line that scrolls sideways. Before, it sat at the top right of the Stream and wrapped.

## What was done

- One row, 44 points high, in a ScrollArea with momentum. The row ends at the top of the Soft keyboard.
- The Keyboard toolbar's background runs edge to edge. Its buttons stay inside the safe area.
- The hide button stays fixed at the right end. The More keys panel opens as a second row above the first, and scrolls on its own.
- The row stays drawn while the keyboard slides down after hiding. Then the Keyboard handle comes back.
- crate::soft_keyboard holds HeightSlide, Curve, report_height, height and toolbar_bottom.
- iOS: keyboardWillChangeFrame calls lumen_soft_keyboard_height(height, seconds, curve).
- Android: the GameActivity IME window insets are polled on each event-loop turn. The height slides over 200 ms, using Android's show and hide curves.
- Drawing and drag tests are in shell/overlay/extra_keys.rs, because the overlay is private to the crate.
- phone_keyboard.rs tests where the toolbar ends for heights 0, 291 and 336. soft_keyboard.rs tests the bridge and the slide.
- Two faults only the real iPhone showed, both older than this task and both fixed here, as the row needs them:
  - Turned with the keyboard up, iOS says hidden and then shown. The toolbar took the first and missed the second, so the hide button was off and typed text was dropped. SoftKeys now follows a keyboard the system brings back (platform_hid).
  - During a Stream egui-winit gets no resize events, so a turned iPhone kept the upright safe area and Esc sat at the Dynamic Island's edge. shell/safe_area.rs now reads it for each frame on iOS.
- shell/safe_area.rs: a stale comment and assertion about the old place were fixed.

## Decisions

- iOS's keyboard curve (raw value 7) is private. A steep ease-out Bezier (0.23, 1, 0.32, 1) stands in for it.
- The height is how much of the window the keyboard covers. So a docked iPad shortcut bar counts. A floating, split or hardware keyboard gives 0.

## What failed on the way

- The task note named F1 (pairing crypto). Its check is about pairing vectors, so it never covered the toolbar. The toolbar came from F37 and F42. Their checks asserted that the toolbar was at the top (toggle.top() < 120) and that every button was on screen. Wrapping at the top right passed those checks. So the tests pinned the design the person did not want, and lumen did not know the keyboard's height.
- The Mac did not answer, so the iPhone app was built on Linux. The toolchain was Swift 6.4.2 with the iPhoneOS 27.1 SDK and ld64.lld. The build recipe is in docs/native.md of another project. ring's build needs SDKROOT set, or it looks for xcrun. Linked against SDK 27.1, the app stops at launch on iOS 27 in UIKit's check for the scene lifecycle. Linked with SDK version 26.0, it runs. Filed as B40. The build scripts were scratch files and are not committed.
- The iPhone's Tailscale was off, so the Test host was bound to the LAN address.

## Checked

- Reproduced on main, before the fix. The new tests in shell/overlay/extra_keys.rs ran against main's drawing code, with only the ignored height argument added. Five failed:
  - the_row_is_one_line_that_ends_at_the_keyboards_top: the toolbar was [57,8]-[382.5,92], and [0,800]-[390,844] was wanted.
  - a_sideways_drag_scrolls_the_row_and_taps_nothing: nothing to scroll.
  - a_flick_keeps_scrolling_after_the_finger_lets_go.
  - more_opens_a_second_row_above_that_scrolls_on_its_own: y 8 to 252, where 756 to 844 was wanted.
  - the_row_stays_clear_of_the_safe_area_and_rides_the_keyboard_down.
  After the fix, the same tests pass.
- `scripts/check-targets.sh` passed for all targets. It ran again on the final code.
- Android emulator (API 34, its own keyboard) against the Test host. See android-emulator.jpg.
  - The row sits on the keyboard. A swipe scrolls it. The More keys panel opens. The row scrolls sideways.
  - Host log: 0 Input packets while scrolling and while opening the More keys panel. One F4 press and release for a tap on F4.
  - Turning the phone: Android closes its keyboard, and the toolbar follows.
  - Screen recording: the row settles about 80 ms after the keyboard. The emulator draws in software at 50 ms per frame, and it told lumen the height 42 ms late.
- Pictures in this folder: before-upright.png, before-sideways.png, after-upright.png and after-sideways.png. The grey block is the keyboard. Upright shows: hidden, shown, Ctrl latched, More keys panel. Sideways shows: shown, More keys panel.
- Spec review: no behaviour bug found. It found the stale comment and assertion in shell/safe_area.rs, now fixed.

- iPhone 15 Pro (iOS 27.0.1) against the Test host, driven through WebDriverAgent:
  - iphone-upright.jpg: the row on the keyboard, scrolled to ⋯, the More keys row, and the taller emoji keyboard, which the row rose to meet.
  - Host log: 0 Input packets while scrolling both rows and opening ⋯.
  - iphone-sideways-before-after.jpg: before the safe-area fix (top) Esc at the screen's edge; after it (bottom) clear of the cutout.
  - Failing before the visibility fix: after a turn with the keyboard up the hide button was off. The new test a_keyboard_that_comes_back_by_itself_has_its_toolbar_again failed on that code too. After it: the button is lit both ways round, and "date" typed after the turn reached the Host (8 key packets).
  - iphone-slide-up.jpg, from a screen stream of about 40 frames a second: going up, the row's lower edge is within about 15 points of the keyboard's top from the third moving frame on, and touches it at rest. Going down it trails by a frame or two (one frame showed a wider gap), stays at the bottom for about 0.3 s, then the Keyboard handle comes back.
- `scripts/iphone-check.sh phone` itself did not pass: its text recognition tapped "Pair with Apollo's one-time PIN" for "Pair". The steps above were driven with one-off scripts instead.
- Left as found: Test host and emulator stopped; the iPhone has lumen installed, as after every iPhone check.

## Not verified

- How the slide looks on a real Android phone. None was attached.
- An iPad, in floating, split and shortcut-bar modes.
- A hardware keyboard on a device.

- The iPhone app as Xcode builds it: the Mac did not answer. The same Swift and Rust were built on Linux.
- Once, on the emulator, a digit typed with adb into Address came out twice (100.0.2.2). It did not happen again and was not looked into.
