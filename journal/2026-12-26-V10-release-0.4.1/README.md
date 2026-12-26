# V10: release 0.4.1

- Bumped the version the same places V2-V9 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.4.1, build 10) and
  `android/app/build.gradle.kts` (0.4.1, versionCode 10).
- Why 0.4.1, a patch, not 0.5.0: since 0.4.0 only fixes landed, and none adds a feature.
- The fixes that reach the iPhone and iPad app:
  - B100: in Trackpad mode, turning the phone leaves the Host's pointer at its place on the desktop.
  - B101 and B104: on the Control stream, a refused datagram, or a send that a downed link refuses, counts as
    lost, so link_watch decides and the Stream reconnects. B101's symptom was seen on Windows.
  - B103: video and audio: the same, a closed Host port no longer ends the Stream or its sound.
  - B106 is in the code but changes nothing for a person today: VideoToolbox keeps 4:4:4 HEVC as 4:4:4, and
    lumen does not ask for 4:4:4 on Apple devices.
  The rest is tests, the Fake Host and checks: B102, B105, B107, T156, T158, T158a, R65.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "move Unreleased
  entries" and "release workflow passed" checks do not apply as written. The release is
  `scripts/release.sh 0.4.1` (docs/release.md), in the order V6-V9 used: dry run, then `agent-runner done`,
  then the real run in the foreground, then `gh release view v0.4.1` before `finish`.
- The release carries only the iPhone and iPad IPA. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.4.1: 955 passed, 0 failed, 13 ignored.
- `scripts/release.sh --dry-run 0.4.1`: built the IPA; altstore-source.json names 0.4.1; the IPA's Info.plist
  says 0.4.1, build 10, io.github.fizl0.lumen.
- CI (`ci.yml`) run 51942376266 on main c44dc6a, the same code without the version bump: test on Windows, test on
  macOS, and the app run on Windows and the macOS .dmg all passed; the UI lab job is skipped by design. On macOS
  the tests that failed in earlier runs no longer fail: hevc_444_decodes_with_the_best_decoder and both
  videotoolbox_444 tests reported ok, and first_audio_ping_leaves_well_after_first_video_ping passed (what R66
  asks). The videotoolbox_444 tests also report ok when they skip, and cargo hides the SKIP line of a passing
  test, so whether they really decoded there stays open for T160.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went, and `gh release view v0.4.1` shows it.
- The 0.4.1 IPA was not installed on an iPhone or iPad. B100 was checked by offline tests and live in the UI lab
  on the desktop, not on a phone or in the Simulator. B101, B103 and B104 by offline tests (B101 also on Windows
  in CI), not with a real network change on a device. T157 and R65a (iPhone 15 Pro checks) are still open: the
  phone was held by another project.
- R65: the freeze T156 saw once in the Simulator (Host gone, then phone turned) was not reproduced, and its
  cause is unknown.
- The tag points at the task/V10 commit, not a merge commit on main, as for V2-V9.
