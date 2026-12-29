# B139: the system Back did nothing during a Stream on Android

Result: fixed, and checked on the Android 14 emulator (AVD hst34) and partly on Android 16 (API 36, a throwaway
emulator in the scratch folder), against the Test host. No real phone was used.

Date: 2026-12-29
Branch: task/B139

## Bug

During a Stream, the system Back did nothing on Android. winit gives Android's KEYCODE_BACK as the logical key
BrowserBack, with an Unidentified physical key. `stream_input.rs` only read PhysicalKey::Code, so the key never
matched.

The task linked "still broken after T49". That link looks automatic, and it is wrong. T49 started five Streams and
read logcat (the decoder flush and decode lines) and checked that the picture showed. It never pressed Back or opened
the Edge menu, so it could not see this. T49 was about decoding (B16, F39), not about Back.

## Reproduction (before the fix)

Run on main's code at c6e2949f, with the check failing, on the Android 14 emulator.

- `adb shell input keyevent 4` during a Stream changed nothing (before-key.jpg).
- With gesture navigation (`adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural`),
  a swipe from the left edge (`input swipe 5 1200 500 1200 300`) opened no Edge menu either. Android took it as
  Back (before-swipe.jpg). So with gesture navigation there was no way to End the Stream.

## Fix

- New module `crates/lumen-app/src/shell/system_back.rs`. It knows the system Back and decides what it does.
- `crates/lumen-app/src/shell/stream_input.rs` calls it on the phone layout.
- Back opens the Edge menu. Back again closes it.
- In the End confirm, Back cancels and goes back to the Stream, as its Cancel does.
- In a Host command's question, Back goes back to the menu.
- A release does nothing. A held Back's repeats do nothing. Back while the Stream is ending does nothing.
- A keyboard's own browser Back key has a physical code, so it still goes to the Host path.

Also `android/app/src/main/AndroidManifest.xml`: `android:enableOnBackInvokedCallback="false"` on the activity.
lumen targets SDK 36, and on Android 16 such an app gets no Back key by default. Shown on the API 36 emulator with the
same fix with and without the line (android16-without-and-with-manifest-line.jpg: top row without, bottom row with;
columns: Stream, edge swipe, edge swipe, keyevent 4, keyevent 4). Without the line, Back during a Stream left lumen
for the home screen. With it, Back closed and opened the Edge menu. Back in lumen's Settings on Android 16 with the
line returns to the Host list and stays in lumen.

Side effect on Android 16: Back on the Host list no longer leaves lumen, as on Android 14 already (winit takes the key).

## Checks after the fix (passing)

On Android 14:

- Three-button navigation, `keyevent 4` twice: the menu opens, then closes (after-key.jpg). The first column is the
  Host list after End Stream, then the Stream, the menu, and the Stream.
- Gesture navigation: an edge swipe opens the menu, an edge swipe closes it, the key opens it, the key closes it
  (after-gesture.jpg).
- Soft keyboard up: Back hides the keyboard first, and the next Back opens the menu. End Stream, then Back cancels
  the End confirm. End then really ended the Stream (after-keyboard-and-end-confirm.jpg).
- Five tests in `crates/lumen-app/tests/android_back.rs` pass.

On Android 16 (API 36), the Back key with and without the manifest line (android16-without-and-with-manifest-line.jpg).

Tried and failed:

- Installing over the AVD's lumen was refused, because that build is signed with another key. It was uninstalled in
  the read-only session.
- Switching the navigation mode closes lumen, as Android restarts the app for it. Start the Stream after switching.
- The API 36 emulator first refused to start. Its SDK root needs the platform-tools and platforms folders.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- The back swipe on Android 16. That emulator image's back gesture did not work at all, not in Android's own
  Settings either. So lumen got the edge swipes itself and opened the menu. Only the Back key was checked there.
- Android 15. There is no image here.
- Back from a Host command's question. Unit test only, as the Test host (Sunshine) has no Host commands.

## Left in place

Nothing. The emulators and the Test host are stopped. The API 36 image was in the session's scratch folder.
