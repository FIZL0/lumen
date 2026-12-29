# V18: release 0.6.1

- Bumped the version the same places V2-V17 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.6.1, build 18) and
  `android/app/build.gradle.kts` (0.6.1, versionCode 18).
- Why 0.6.1, a patch, not a minor: V8's rule. Only fixes since 0.6.0; no new feature reaches the iPhone and iPad
  app.
- Fixes in shared code, so they reach the iPhone and iPad app:
  - B141: key presses and clicks lost in a short gap in the link reach the Host about 0.1 s after the link is back
    (before: up to 2 s). A Wi-Fi that itself holds packets is not changed.
  - B128: after an Apollo Host froze, the Stream comes back on a new Virtual display, not the physical one. Only
    for Desktop or Apollo's Virtual Display app; any other app still comes back on the physical display.
- For the desktop and macOS, no download in this release:
  - B116: leaving fullscreen on macOS in a lumen that opened fullscreen gives back the remembered size.
    This is the second fix; two green runs on GitHub's macOS.
  - B140: lumen.app started from Finder looks for Tailscale computers through the Tailscale app's own command.
    Unit-tested, not run on a Mac.
- Android only, not released, version number only:
  - B139: the system Back opens the Edge menu in a Stream.
  - B137: a hardware keyboard's Left, Right, Home and End reach the Host with the Soft keyboard up.
- Tests, scripts and tidying, nothing a user sees: F89a, B126, T184, T187, C13.
- Known, open, in this release:
  - B143: a freeze of about 3 s, and one of 4 to 4.5 s, can still lose the Virtual display.
  - B54: after Disconnect, the Host list says "streaming to someone" though nobody is.
  - B86: Found nearby is empty (the person's report).
  - B142: scripts/apollo-host/foundation.sh, a test script, shows the pairing PIN in the process list for a moment.
  - B67: closing the window on Wayland crashes lumen. Desktop only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts do not apply. The
  release is `scripts/release.sh 0.6.1` (docs/release.md), in the same order as V17: dry run, then
  `agent-runner done`, then the real run in the foreground, then `gh release view v0.6.1` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.

## Checks

- `cargo test --locked --workspace` at 0.6.1: 1110 passed, 0 failed, 16 ignored.
- `scripts/release.sh --dry-run 0.6.1`: built the IPA; altstore-source.json names 0.6.1; the IPA's Info.plist
  says 0.6.1, build 18, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52482600086 on main 2f2b42bc, the same code without the version bump: passed. That is the tests on
  Windows and macOS, the app run on Windows and the macOS .dmg.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went,
  and `gh release view v0.6.1` shows it.
- The 0.6.1 IPA was not installed on an iPhone or iPad.
- B141 in a real Wi-Fi roam with a person typing.
- B128 on an iPhone or iPad: checked live from the Linux desktop only.
- B140 on a Mac: the MacBook Air does not answer.
- The tag points at the task/V18 commit, not a merge commit on main, as before.
