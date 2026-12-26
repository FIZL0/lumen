# V5: release 0.2.3

- Bumped the version the same places V2-V4 did: the Cargo workspace (`Cargo.toml`, crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.2.3, build 5) and
  `android/app/build.gradle.kts` (0.2.3, versionCode 5).
- Why 0.2.3, a patch: since 0.2.2 only fixes landed (B83 zoomed pointer stays on screen in Trackpad mode,
  B84/B85 the 'Ending the Stream…' HUD from the Edge menu and the Key combo), plus checks and tooling
  (T126, T128, T129, T131-T134, R64). No new features.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests). The release is
  `scripts/release.sh 0.2.3` (docs/release.md), run after `agent-runner done` has pushed task/V5.

## Not verified

- The tag points at the task/V5 version-bump commit, not a merge commit on main; the runner merges after
  this session ends, as for V2-V4.
