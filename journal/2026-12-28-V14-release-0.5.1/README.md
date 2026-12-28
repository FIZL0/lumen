# V14: release 0.5.1

- Bumped the version the same places V2-V13 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.5.1, build 14) and
  `android/app/build.gradle.kts` (0.5.1, versionCode 14).
- Why 0.5.1, a patch, not a minor: V8's rule. A new feature that reaches the iPhone and iPad app takes a minor
  bump, and fixes alone take a patch. Everything since 0.5.0 is fixes, one speed-up (F86) and checks, so no new
  feature.
- The fixes in the app, so they reach the iPhone and iPad app:
  - B118: on the iPhone, the first swipe up from the bottom edge stays in lumen during a Stream; two quick swipes
    still leave. Seen on the iPhone 15 Pro.
  - B120: when the device's decoder refuses 4:4:4 (see Chroma), the Stream starts again at 4:2:0 by itself. Tested
    with H.264 in the Simulator, not on an older device.
  - F86: the 4:4:4 copy on the iPhone 15 Pro at 2556x1438 takes 1.1 ms (was 5.7 ms), and decode plus copy takes
    10.0 ms (was 13.3 ms).
  - B121: after a connect that could not reach the Host, lumen looks again by itself. The Host's row in the Host
    list turns Offline (with Wake when lumen knows the MAC address) and goes online again once the Host answers.
  - B122: the Cannot Connect alert says in plain words what to do for a Host that does not answer and for a codec
    the Host lacks. Other reasons keep their own text. The log keeps the technical reason.
  - B123: a connect that fails before its first picture closes the app it started on the Host. Apps that ran
    before the connect stay open.
- The rest is checks and tooling:
  - R65a: no freeze in five runs on the real iPhone when the Host goes away and the phone is turned.
  - T180: the Try these by hand list went from 11 checks to 5.
  - T182: the iPhone check (`scripts/iphone-check.sh`) accepts a late Local Network prompt.
  - R69: an App use pass on desktop, which filed B121, B122 and B123.
- Known, open, in this release:
  - B124: trying again within about 10 s of a connect that failed at RTSP fails with a decrypt error. The same
    happened before B123. Its fix landed on main while this release waited for CI. It is not in 0.5.1: this branch,
    the tests and the dry run are from before it, and a task may not merge main. It goes in the next release.
  - B125: asking the Host again over RTSP within one connect uses the same AES-GCM key and nonce for two different
    messages, which weakens their encryption. Found by reading the code; older than this release.
  - B116: on macOS, a lumen that opens fullscreen loses its remembered window size (see Window state). Desktop
    only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts of the task do not
  apply as written. The release is `scripts/release.sh 0.5.1` (docs/release.md), in the order V6-V13 used: dry
  run, then `agent-runner done`, then the real run in the foreground, then `gh release view v0.5.1` before
  `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left alone.

## Checks

- `cargo test --locked --workspace` at 0.5.1: 1016 passed, 0 failed, 15 ignored.
- `scripts/release.sh --dry-run 0.5.1`: built the IPA; altstore-source.json names 0.5.1; the IPA's Info.plist
  says 0.5.1, build 14, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52351617773 on main 29290b78, the same code without the version bump: test on
  Windows, the app run on Windows and the macOS .dmg passed. The macOS test job never ran (see Not verified), so the
  run as a whole reads as failed.

## Not verified

- The tests on macOS. GitHub had no macOS machine for the job, twice ("The job was not acquired by Runner of type
  hosted", each after 15 minutes), and the MacBook Air was offline (ssh timed out). The last macOS pass is run
  52277294653, before this release's fixes. The release was not held for it: it has no macOS download.
- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went, and `gh release view v0.5.1` shows it.
- The 0.5.1 IPA itself was not installed on an iPhone or iPad. B118 and F86 used builds of their own branches on
  the iPhone 15 Pro.
- B120 on an older iPhone, iPad or Mac that refuses 4:4:4.
- B118 on an iPad, with the phone sideways, or with a real finger.
- B121 and B122 on a phone by hand. B123 on a live Apollo Host.
- The tag points at the task/V14 commit, not a merge commit on main, as for V2-V13.
