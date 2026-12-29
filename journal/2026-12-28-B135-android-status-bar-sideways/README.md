# B135: the Android status bar hides the top of the picture, held sideways

Result: fixed and checked on the Android 14 emulator. Held sideways during a Stream, the status bar no longer
covers the top of the Host's picture: the title bar shows whole. Upright and on the Host list, the screen looks as
before. A real Android phone is still not checked (T74a).

Date: 2026-12-28
Branch: task/B135

## Bug

On Android, a phone held sideways hid the top of the Host's picture during a Stream. Android's status bar lies over
lumen's edge-to-edge window, so the top of the picture sat under it.

The task linked "still broken after B72". That link was added automatically and is wrong. B72 was a picture that
stops changing, so its check had nothing to do with the status bar.

## Reproduction (before the fix)

Run on main's code at 62815e28, with the check failing:

- Build: `scripts/build-android.sh` with `ABIS=x86_64`.
- Device: Android 14 emulator, AVD hst34 (1080x2400, headless, read-only).
- Host: the Test host at 10.0.2.2:57989. Pairing, then a Stream.
- Turned with `settings put system user_rotation 1`.

The xterm's title bar was under the status bar (before-sideways.jpg). Upright, it showed.

## Fix

- New module `crates/lumen-app/src/shell/status_bar.rs`. It decides: the Stream is up and past the connecting HUD,
  and the window is wider than it is tall. It asks for a change only when the answer changes.
- `crates/lumen-app/src/shell/game_activity.rs` sets or clears the window's FLAG_FULLSCREEN through
  GameActivity_setWindowFlags. Keep-screen-on already works this way.

## Why only sideways

The task wants upright to look as before. Upright, the picture is already clear of the bar. iOS does the same.

## Checks after the fix (passing)

- The title bar shows whole sideways (after-sideways.jpg).
- Upright (after-upright.jpg) and the Host list look as before. The Host list sideways is in
  after-host-list-sideways.jpg, with the bar and the layout clear of it.

Also checked on the emulator after the fix:

- A Stream started while already sideways.
- Soft keyboard sideways: the Keyboard toolbar sits on top of it, and the picture slides up. Hidden again, the
  picture comes back.
- A swipe down from the top shows the bar for a moment, then it goes by itself.
- Turned back upright, the bar is back. Turned sideways again.
- Edge menu sideways.
- End Stream sideways: the Host list shows, as above.
- Portrait on, upright, with the Test host's 16:9 picture: clear of the bar.
- Two unit tests in status_bar.rs pass.

Home and back during a Stream: the Stream showed again, but upright. The emulator's launcher sets user_rotation back
to 0 on Home. It did the same from the Host list (read with `settings get`). That is not lumen's doing.

## Tried and failed

Installing over the lumen already on the AVD was refused, because that build is signed with another key. It was
uninstalled in the read-only session. The AVD itself is unchanged.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one. So a camera cutout and the phone makers' own
  status bars are not seen.
- Android versions other than 14. Only this AVD is here. FLAG_FULLSCREEN is deprecated since Android 11, but it
  works on 14.
- Coming back from Home straight into a sideways Stream. This is the launcher's rotation reset above.
- Upright Portrait with a Host desktop as tall as the phone's screen (for example Apollo's Virtual display). There
  the picture could reach under the status bar. Not tried. A follow-up is filed for it.

## Left in place

Nothing. The emulator and the Test host are stopped.
