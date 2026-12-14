# T31: Android app at run time (F26's skipped check)

Blocked until F31 (the Android Gradle project and cargo-ndk build script) lands.

## What I did

- Looked for something to run: there is no `android/` folder in the repo and no APK. F31, the task that
  makes the APK, is still open in the plan. The SDK, emulator and an x86_64 system image are on this
  machine (`~/Android/Sdk`), so the check can run on the emulator once F31 lands.
- Did not write my own Gradle project for this check. That is F31's whole job, and its files (`android/**`)
  are not this task's.

## Not verified

- Android app at run time, including leaving the app and coming back to it mid-Stream: there is no APK until
  F31 lands. Blocked with `--after F31`.
