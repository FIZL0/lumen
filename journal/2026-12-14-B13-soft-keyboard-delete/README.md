# B13: Android Soft keyboard delete key is lost

## What I did

- Built main's APK for x86_64 (`ABIS=x86_64 scripts/build-android.sh`) and ran it on the AVD hst34 (Android 14,
  API 34; headless, read-only, `-gpu swiftshader_indirect -port 5590`). The emulator was stopped at the end.
- **Main crashed at start.** Logcat: `Fatal signal 11 (SIGSEGV)` in `android_main`. llvm-addr2line on the
  unstripped .so put frame #0 in `GameActivity_isSoftwareKeyboardVisible`, called from `about_to_wait` by
  `soft_keys::take_platform_visibility` (added in B8). It was given `android_app().activity_as_ptr()`, which in
  android-activity 0.6 is the activity's Java object (a JNI global reference), not the native `GameActivity`
  struct the C function reads. B8 had not run on Android (its journal says so).
  - Fix, in the same file: `android_ime_visible()` asks the window over JNI instead
    (`getWindow().getDecorView().getRootWindowInsets().isVisible(WindowInsets.Type.ime())`), the way
    `clipboard.rs` reaches the activity. It gives None on Android 10 (no `Type.ime()`) or with no window yet.
  - I fixed this here, not as a separate task: without it no Android check of B13 can run, and it is in
    B13's one file.
- **Before (reproduced on main's text handling).** Built main + only the crash fix (`take_typed` as on main).
  Tapped the Address field, typed `host` on the soft keyboard's keys, and tapped its delete key twice.
  The field still said `host`: both deletes were lost.
  ![Before: host typed (top); after two delete taps, still host (bottom)](before-main.png)
- **Fix.** `take_typed` keeps eight spaces (`EDITOR_PLACEHOLDER`) in the GameActivity's text state, with the cursor
  at the end, instead of an empty editor. Each time it reads the state (outside a composition), the pure
  `text_state_keys` compares it with the placeholder. It trims what both share at the start and at the end.
  Each placeholder character that is missing becomes a Backspace, and the new text becomes one Text. Then the
  state is set back to the placeholder. While no keyboard is up, `about_to_wait` already calls `take_typed` on
  every loop (its result is dropped there), so the placeholder is in place before a keyboard shows.
  - Spaces: no keyboard finds a word in them to suggest for, or to compose again when deleting into it.
  - The trimmed shared end means text typed after the keyboard moved the cursor into the placeholder (Gboard's
    space-bar swipe) is sent as just that text, not as deletes plus spaces.
- **After.** The same steps on the fixed build: `host`, then two delete taps: `ho`. No fatal line in logcat.
  ![After: host typed (top); after two delete taps, ho (bottom)](after-fix.png)
- Unit tests in `soft_keys.rs`: `the_editor_text_state_turns_into_typed_text_and_deletes` (no change, typed text
  ASCII and not, one delete, three deletes, the whole placeholder deleted, a delete then a letter, text typed
  in the middle) and `composing_text_becomes_one_commit_once_composed`.
- Spec review: it pointed out that the wait during a composition had no test. I moved that decision into the pure
  `editor_keys(text, composing)` and tested it: left alone while composing, the whole word once committed.
  `cargo ndk -t x86_64 check` still builds. The emulator check ran before this refactor, which moved no logic.
- Known limits, accepted. (1) A diff of text cannot tell some edits apart when both land before lumen reads
  the editor. For example, a delete and then a space typed leave eight spaces, so both are lost. Each keyboard
  change wakes the loop, so this needs two edits within one loop. (2) A word delete sends at most eight
  Backspaces, the length of the placeholder.
- `scripts/check-targets.sh`: the host and aarch64-apple-ios checks pass. Its aarch64-linux-android step fails
  before lumen's code, in android-activity's build script: `failed to find tool "aarch64-linux-android-clang++"`.
  The script sets CC but not CXX for that target. That is a problem of the script, not of this change (filed).
  The Android code itself compiled for x86_64 through `scripts/build-android.sh` (cargo-ndk), and that build ran
  on the emulator.

## Not verified

- A Stream on Android: the delete key reaching a Host as Backspace. The Keyboard toolbar is not drawn on Android
  (B14), so the Stream's soft keyboard cannot be shown there yet. The Stream uses the same `take_typed`.
- The B8 path on Android, now through JNI: the back key hiding the keyboard and the Keyboard toolbar following. It
  needs a Stream with the toolbar, which B14 blocks. Checked only that the app no longer crashes, and that the
  Host list and Address field work with the keyboard shown and hidden.
- A real Android phone and keyboards other than the emulator's AOSP keyboard (Gboard, SwiftKey). None is here.
- Holding delete (repeat and word delete): not tried. A word delete over the spaces gives at most eight Backspaces.
