# V8: release 0.3.0

- Bumped the version the same places V2-V7 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.3.0, build 8) and
  `android/app/build.gradle.kts` (0.3.0, versionCode 8).
- Why 0.3.0, a minor bump, not 0.2.6: since 0.2.5 a new feature of the phone app landed. V2 took a minor bump for
  new features, while V3-V7 were patches because they had none for the iPhone release. The feature:
  - F81a: in a phone Stream, the Host's picture slides above the Soft keyboard (Picture slide).
  - F81b: the pointer stays in that area while moving, pinching and panning.
  The fixes:
  - B91: the macOS .dmg is built on macOS 15 and says the oldest macOS it opens on.
  - B93: on an iPad, the Keyboard toolbar goes on top of a split or undocked Soft keyboard that would cover it.
  - B95: the Host list keeps looking after every Stream end, so the Host shows online again by itself.
  The rest is checks and tooling (B92, T145, T147, T148, T150, T151).
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "move Unreleased
  entries" and "release workflow passed" checks do not apply as written. The release is
  `scripts/release.sh 0.3.0` (docs/release.md), in the order V6 and V7 used: dry run, then `agent-runner done`,
  then the real run in the foreground, then `gh release view v0.3.0` before `finish`.
- The release carries only the iPhone and iPad IPA. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.3.0: 914 passed, 0 failed, 13 ignored.
- `scripts/release.sh --dry-run 0.3.0`: built the IPA; altstore-source.json names 0.3.0; the IPA's Info.plist
  says 0.3.0, build 8, io.github.fizl0.lumen.

## Not verified

- The upload itself: this journal is committed by `done`, before the real run. The session's `finish` line says
  how it went, and `gh release view v0.3.0` shows it.
- The 0.3.0 IPA was not installed on an iPhone or iPad. F81a and F81b were checked by offline tests only; the
  live look is F81a1, still open. B93 was checked in the iPad mini Simulator only, not on a real iPad.
- The tag points at the task/V8 commit, not a merge commit on main; the runner merges after this session ends,
  as for V2-V7.
