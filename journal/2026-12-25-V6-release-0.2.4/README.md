# V6: release 0.2.4

- Bumped the version the same places V2-V5 did: the Cargo workspace (`Cargo.toml`, crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.2.4, build 6) and
  `android/app/build.gradle.kts` (0.2.4, versionCode 6).
- Why 0.2.4, a patch: since 0.2.3 the only new feature is the UI lab (`lumen --lab`, F79/F80/C11), a developer
  tool on the desktop that is not part of what the iPhone release offers. The rest is checks and tooling
  (B87, B87a, T135, T137, T138, T139).
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests). The release is
  `scripts/release.sh 0.2.4` (docs/release.md).
- Found: v0.2.3 was never published, although V5 was ticked as released: no tag and no GitHub release. V5 ran
  `agent-runner done` first and then started release.sh in the background; its session ended before the script
  finished. 0.2.4 includes everything from 0.2.3 (B83 zoomed pointer stays on screen in Trackpad mode, B84/B85
  the 'Ending the Stream…' HUD). The version number 0.2.3 is skipped, not reused.
- Tried: pushing task/V6 by hand to publish before `agent-runner done`. The git fence refuses it, as only `done`
  pushes the branch. So V6 does a dry run first, then `done`, then release.sh in the foreground, and checks
  `gh release view v0.2.4` before `finish`. docs/release.md now says so.

## Checks

- `cargo test --locked --workspace` at 0.2.4: 890 passed, 0 failed, 12 ignored.
- `scripts/release.sh --dry-run 0.2.4`: built the IPA in 15 s; altstore-source.json names 0.2.4.

## Not verified

- The upload itself: this journal is committed by `done`, before the real run. The session's `finish` line says how
  it went, and `gh release view v0.2.4` shows it.
- The 0.2.4 IPA was not installed on an iPhone.
- The tag points at the task/V6 version-bump commit, not a merge commit on main; the runner merges after
  this session ends, as for V2-V4.
