# V9: release 0.4.0

- Bumped the version the same places V2-V8 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.4.0, build 9) and
  `android/app/build.gradle.kts` (0.4.0, versionCode 9).
- Why 0.4.0, a minor bump, not 0.3.1: since 0.3.0 a new behaviour of the phone app landed on iPhone and iPad, as
  V2 and V8 did for features. The feature:
  - F82: on a hardware keyboard, Tab, arrows, Esc, F keys and Ctrl chords reach the Host.
  - With F82, B94: hardware keyboard keys reach the Host from the start of a Stream, with no tap on the
    Keyboard toolbar first.
- The fixes:
  - B97: the Keyboard toolbar no longer stays behind a split or undocked Soft keyboard after an iPad is turned.
  - B98: in Trackpad mode, lumen's guess of the Host's pointer is right when the Host's desktop has another size
    or Black bars, so a Picture zoom or Picture slide keeps the pointer in view.
  - F81a1: the pointer's place is kept when a turn restarts the Stream at another size.
  The rest is checks and tooling (T152, T153, T154, T155, B99).
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "move Unreleased
  entries" and "release workflow passed" checks do not apply as written. The release is
  `scripts/release.sh 0.4.0` (docs/release.md), in the order V6-V8 used: dry run, then `agent-runner done`,
  then the real run in the foreground, then `gh release view v0.4.0` before `finish`.
- The release carries only the iPhone and iPad IPA. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.4.0: 934 passed, 0 failed, 13 ignored.
- `scripts/release.sh --dry-run 0.4.0`: built the IPA; altstore-source.json names 0.4.0; the IPA's Info.plist
  says 0.4.0, build 9, io.github.fizl0.lumen.

## Not verified

- The upload itself: this journal is committed by `done`, before the real run. The session's `finish` line says
  how it went, and `gh release view v0.4.0` shows it.
- The 0.4.0 IPA was not installed on an iPhone or iPad. B94, F82, B97 and F81a1 were checked in the Simulator
  only, not on a real iPhone or iPad; B98 by offline tests, a live run on this desktop and an iPhone Simulator
  run (T155). `scripts/iphone-check.sh` was not rerun on the iPhone 15 Pro after B98 and B99; that is T157, still
  open. The split keyboard on a real iPad is T154, waiting on the person.
- The tag points at the task/V9 commit, not a merge commit on main, as for V2-V8.
