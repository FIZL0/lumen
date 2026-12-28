# V12: release 0.4.3

- Bumped the version the same places V2-V11 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.4.3, build 12) and
  `android/app/build.gradle.kts` (0.4.3, versionCode 12).
- Why 0.4.3, a patch, not 0.5.0: this release carries only the iPhone and iPad IPA, and what reaches that app
  since 0.4.2 is fixes. V3-V7 used the same rule (see V8): patches, because they had no feature for the iPhone
  release.
- Two features landed, both desktop only:
  - F84: lumen's window opens with the size and fullscreen it was left with (Window state).
  - F85: the fullscreen Key combo works on the Host list too, and ending a Stream keeps fullscreen.
- The fixes that reach the iPhone and iPad app:
  - B112: on an iPad, lumen's window really resizes (UIRequiresFullScreen removed). No squashed picture after a
    corner drag, and the window controls no longer cover Settings.
  - B111 and B111a: on an iPad, the Keyboard toolbar stays on an undocked or split Soft keyboard after a turn or
    a drag, also in a window smaller than the screen.
  - Shared code:
    - B110: a changed window size no longer closes the app running on an Apollo Host with the Virtual display.
      It stays open, and the New shape notice says how to get the new shape.
    - B113 and B114: Apollo's built-in Virtual Display app follows the new shape like Desktop. B114 also works
      with lumen's Virtual display setting off.
- The rest is checks and tooling: T165, T167, T168, T169, T171, T172.
- Known, not in this release's IPA: B116 (open). On macOS, a lumen that opens fullscreen loses its remembered
  window size. Desktop only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "move Unreleased
  entries" and "release workflow passed" checks do not apply as written. The release is
  `scripts/release.sh 0.4.3` (docs/release.md), in the order V6-V11 used: dry run, then `agent-runner done`,
  then the real run in the foreground, then `gh release view v0.4.3` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.4.3: 989 passed, 0 failed, 14 ignored.
- `scripts/release.sh --dry-run 0.4.3`: built the IPA; altstore-source.json names 0.4.3; the IPA's Info.plist
  says 0.4.3, build 12, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52244476978 on main f1116e1f, the same code without the version bump: test on
  Windows, the app run on Windows and the macOS .dmg passed. test on macOS got no runner within 15 minutes
  (GitHub capacity) in the first attempt, so it was rerun once and passed.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went, and `gh release view v0.4.3` shows it.
- The 0.4.3 IPA was not installed on an iPhone or iPad. B111, B111a and B112 were checked in the iPad mini
  Simulator, not on a real iPad. B113 and B114 were checked by offline tests only. B110 was checked live on the
  Apollo test host from the desktop. T157 and R65a (iPhone 15 Pro checks) and T163 and T154 (real iPad checks)
  are still open.
- The tag points at the task/V12 commit, not a merge commit on main, as for V2-V11.
