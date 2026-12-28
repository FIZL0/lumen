# V13: release 0.5.0

- Bumped the version the same places V2-V12 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.5.0, build 13) and
  `android/app/build.gradle.kts` (0.5.0, versionCode 13).
- Why 0.5.0, a minor bump, not 0.4.4: V8's rule. A new feature that reaches the iPhone and iPad app takes a minor
  bump, and fixes alone take a patch. This release has one such feature.
- The feature, F83: macOS and iOS ask the Host for 4:4:4 HEVC when the Host lists it, so coloured text is sharp.
  Seen on the iPhone 15 Pro.
- The fixes in shared code, so they reach the iPhone and iPad app too:
  - B119: Apollo's built-in Virtual Display app takes a tall window's shape with lumen's Virtual display setting
    off (no black bars). Seen live on the Apollo test host from the desktop. T173's case 2 had shown the bars.
  - B115: with Apollo's Virtual Display app running in place of Desktop, a resize now shows the New shape notice.
    T173's case 4 was the live check, and it passed on a real Apollo Host. T175 settled it from that case
    (commit e6cf5d1f) and did not run it again. That live run was on the code before B119, which changed the same
    code; T175 says the final code was not run live. The offline tests pass on this branch.
  - B117: lumen logs why a connect failed before the first picture. R68 found that a failed connect was never
    logged.
- The rest is checks and tooling:
  - T157: iPhone 15 Pro checks (pinch, turn, hardware keys). Found B118.
  - T173: live resize with Apollo's Virtual Display app. Found B119.
  - T175: the live check of B115, settled from T173's case 4.
  - T176: a stopped Apollo test host counts as free, so tasks that need it start.
  - T177: turning the iPhone keeps an Apollo app open; up.sh keeps the VM's memory and CPU limits.
  - T178: check that a stopped Apollo test host shows as free in agent-runner status.
  - T179: `app-user.sh start apollo` retries while Apollo answers 403.
  - R68: the first Stream that never starts. Not reproduced in 80 starts.
- Known, open, in this release:
  - B120: when a device's decoder refuses 4:4:4, there is no picture until the person sets Colour to
    "4:2:0 only". Found by reading the code, not seen; older iPhones, iPads and Macs are untried. The release was
    not held for it: the setting is a workaround.
  - B118: on the iPhone, the first swipe up from the bottom edge leaves lumen for the app switcher.
  - B116: on macOS, a lumen that opens fullscreen loses its remembered window size. Desktop only.
  - F86 (faster copy of 4:4:4 pictures) is open: 4:4:4 decode plus copy took 13.3 ms vs 7.8 ms at 2556x1438.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts of the task do not
  apply as written. The release is `scripts/release.sh 0.5.0` (docs/release.md), in the order V6-V12 used: dry
  run, then `agent-runner done`, then the real run in the foreground, then `gh release view v0.5.0` before
  `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left alone.

## Checks

- `cargo test --locked --workspace` at 0.5.0: 994 passed, 0 failed, 14 ignored.
- `scripts/release.sh --dry-run 0.5.0`: built the IPA; altstore-source.json names 0.5.0; the IPA's Info.plist
  says 0.5.0, build 13, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52277294653 on main 7262c4bf, the same code without the version bump: test on Windows and
  macOS, the app run on Windows and the macOS .dmg passed.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went, and `gh release view v0.5.0` shows it.
- The 0.5.0 IPA itself was not installed on an iPhone or iPad. F83 and T177 used builds of their own branches on
  the iPhone 15 Pro.
- 4:4:4 on older iPhones, iPads and Macs (B120).
- B115 on the final code, with B119 in it, live. See the B115 bullet above.
- The tag points at the task/V13 commit, not a merge commit on main, as for V2-V12.
