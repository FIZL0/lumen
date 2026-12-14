# T31: Android app at run time (F26's skipped check)

The first attempt waited for F31 (the Android Gradle project and cargo-ndk build script). This is the check after F31 landed.

## What I did

- Built the APK for x86_64 with `ABIS=x86_64 scripts/build-android.sh`. Ran it on the AVD hst34 (Android 14, API 34).
- The emulator ran headless and read-only (`-read-only -no-window -gpu swiftshader_indirect -port 5590`). Stopped it at the end.
- Started the virtual test host with `scripts/test-host/up.sh`, at debug log level. The emulator reaches it at 10.0.2.2:57989. Stopped it at the end with `down.sh`.
- The app launched and drew the Host list.
- Bug found and fixed: tapping the Address field showed the Soft keyboard. Nothing typed reached the field. Logcat showed winit dropping every keystroke: `Unknown android_activity input event TextEvent(TextInputState { text: "10.0.2.2", … })`. winit 0.30 does not turn the GameActivity's text events into Ime events. The Stream's keyboard already reads the activity's text state itself (`soft_keys::take_typed`), but lumen's own text fields did not.
- Fix: `crates/lumen-app/src/shell/field_keys.rs` now runs on both phones. NEEDED is true for Android and iOS. Only iOS calls the Swift show and hide hook. On Android, egui-winit's `set_ime_allowed` shows the keyboard. `about_to_wait` in `crates/lumen-app/src/shell/mod.rs` reads typed text for a focused field with `soft_keys::take_typed`.
- The "one more frame when focus moves" fix from T32 (commit 6712276) was also in this session, and it helped the keyboard show.
- After the fix, typing "10.0.2.2:57989" put it in the Address field.
  ![Address field on the emulator: typed; then after two taps on the keyboard's delete key, unchanged](address-typing.png)
- Pairing: tapped Pair, read the PIN off the screen, and entered it with `scripts/test-host/pin.sh`. Paired.
- Connect started a Stream. The Host log shows the session and libx264 encoding.
- For about 80 s after Connect, the screen stayed plain grey. Nothing was drawn. The client kept asking the Host for IDR frames. Logcat showed the emulator's decoder (`c2.goldfish.h264.decoder`) being flushed about every 15 frames. Then the picture came up and kept updating. The xclock moved, and there were no IDR requests for 25 s.
- Left and came back mid-Stream: pressed Home, waited 10 s, and opened lumen again. It was the same process, with no crash and no restart. The picture was back within about 3 s and kept updating. The Host saw 15 IDR requests during the return, because a new surface means a new decoder. The Stream session stayed up on the Host. Input still reached the Host: a drag and a tap gave 13 input packets in its debug log.
  ![Stream on the emulator: before leaving, 3 s after coming back, 15 s after](stream-leave-return.png)
- Review fix: when no keyboard is shown, `about_to_wait` now empties Android's text state too (`soft_keys::take_typed`, result dropped), so text left there cannot appear in the next field that takes focus. Rechecked on a fresh emulator: typed into the Address field, tapped away, tapped the field again and typed one more letter; it was added to the end.

## Found, filed as follow-ups

- The Soft keyboard's delete key is lost on Android, in lumen's own fields and likely in the Stream too. `take_typed` empties the activity's text state after each commit. With an empty editor, the keyboard's delete only produces an empty TextEvent inside GameActivity. No KEYCODE_DEL reaches winit. (B13)
- On Android, the Keyboard toolbar (and the status overlay) is not drawn during a Stream. Nothing egui draws showed over the picture. Taps where the toolbar should be (top right) did nothing. The iOS Simulator draws the same code. (B14)
- On the emulator, a new Stream shows nothing for about 80 s. The decoder is flushed every ~15 frames and IDR frames are asked for again and again. (R20)
- When Android destroys the activity but keeps the process (it happened on the fresh emulator one second after launch: onStop, saveState, onDestroy), opening lumen again shows a black screen with no lumen log line, until the app is force-stopped. (B15)

## Not verified

- A real Android phone. None is attached. Only the x86_64 emulator was used, with its goldfish decoder and swiftshader GPU.
- Typing into the Host from Android's Keyboard toolbar. The toolbar is not drawn (see above).
- Audio during the Stream on Android. The emulator ran with `-no-audio`.
- Rotation was not tried. The activity being destroyed and made again in the same process was seen, and it is broken: the Host list did not draw the second time (B15). Only Home and back was tried. Android killing the app in the background and opening it again was not tried.
