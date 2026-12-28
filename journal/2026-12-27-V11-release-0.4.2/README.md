# V11: release 0.4.2

- Bumped the version the same places V2-V10 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.4.2, build 11) and
  `android/app/build.gradle.kts` (0.4.2, versionCode 11).
- Why 0.4.2, a patch, not 0.5.0: since 0.4.1 only fixes landed, and none adds a feature.
- The fixes that reach the iPhone and iPad app, since they are in shared code:
  - T161: after a Wake, lumen keeps looking for the Host every 5 seconds, and the Host's row turns online by
    itself.
  - B109: a mouse button held when lumen loses focus or goes to the back is let go on the Host, so the Host no
    longer keeps it down.
- B108 (the Local cursor is hidden over the Host's picture, so only the Host's pointer shows) is a desktop fix.
  This release has no desktop download.
- The rest is tests, checks and CI: T160, T160a, R66, R67, T162, T163, T164, T166.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "move Unreleased
  entries" and "release workflow passed" checks do not apply as written. The release is
  `scripts/release.sh 0.4.2` (docs/release.md), in the order V6-V10 used: dry run, then `agent-runner done`,
  then the real run in the foreground, then `gh release view v0.4.2` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.4.2: 971 passed, 0 failed, 14 ignored.
- `scripts/release.sh --dry-run 0.4.2`: built the IPA; altstore-source.json names 0.4.2; the IPA's Info.plist
  says 0.4.2, build 11, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52221215495 on main a4fd521, the same code without the version bump: test on Windows and the
  app run on Windows passed. test on macOS and the macOS .dmg got no runner within 15 minutes (GitHub capacity)
  in the first attempt, so they were rerun once. Both passed in the second attempt.
- The separate Windows check job (run 52215871079) failed on 04d62cc before it tested anything. T166 fixed the
  cause, and T169 (open) runs it again. It does not affect the IPA.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went, and `gh release view v0.4.2` shows it.
- The 0.4.2 IPA was not installed on an iPhone or iPad. T161 was checked with a simulated sleeping computer on
  the desktop, and B109 by offline tests and live under headless sway, not on a phone. T157 and R65a (iPhone 15
  Pro checks) are still open: the phone was held by another project.
- The tag points at the task/V11 commit, not a merge commit on main, as for V2-V10.
