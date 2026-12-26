# V7: release 0.2.5

- Bumped the version the same places V2-V6 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.2.5, build 7) and
  `android/app/build.gradle.kts` (0.2.5, versionCode 7).
- Why 0.2.5, a patch: since 0.2.4 the only changes are fixes, one log line and checks. The fixes:
  - B88: on an iPad, letters typed on a floating or undocked Soft keyboard reach the Host. Before, they were
    lost in a Stream until the Keyboard toolbar's keyboard button was tapped once.
  - B89: quitting lumen waits at most 2 s for a network task that never yields.
  - B90: the Windows release build, lumen.exe, opens no console window beside the app.
  - T146: lumen logs the GPU adapter's name, backend and device type at info level.
  The rest is checks and tooling (T37, T84, T140, T141, T142, T144, T149).
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so the task's "release workflow
  passed" check does not apply as written. The release is `scripts/release.sh 0.2.5` (docs/release.md), in the
  order V6 used: dry run, then `agent-runner done`, then the real run in the foreground, then
  `gh release view v0.2.5` before `finish`.
- The release carries only the iPhone and iPad IPA. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left as it was.

## Checks

- `cargo test --locked --workspace` at 0.2.5: 891 passed, 0 failed, 13 ignored.
- `scripts/release.sh --dry-run 0.2.5`: built the IPA; altstore-source.json names 0.2.5; the IPA's Info.plist
  says 0.2.5, build 7, io.github.fizl0.lumen.

## Not verified

- The upload itself: this journal is committed by `done`, before the real run. The session's `finish` line says
  how it went, and `gh release view v0.2.5` shows it.
- The 0.2.5 IPA was not installed on an iPhone or iPad. B88 was checked in the iPad Simulator only, not on a real
  iPad: T142 found no machine here can drive one, and wrote the steps for a person.
- The tag points at the task/V7 commit, not a merge commit on main; the runner merges after this session ends,
  as for V2-V6.
