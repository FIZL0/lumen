# V4: release 0.2.2

- Bumped the version the same places V2 and V3 did: the Cargo workspace (`Cargo.toml`, crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.2.2, build 4) and
  `android/app/build.gradle.kts` (0.2.2, versionCode 4).
- Why 0.2.2, a patch: since 0.2.1 only one fix landed, B82 (text copied on an Apollo Host reaches the local
  clipboard on Wayland), plus checks, tooling and docs (T120-T125, T130, R63, D10). No new features.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests). The release is
  `scripts/release.sh` (docs/release.md). It runs after `agent-runner done` has pushed task/V4, because
  `gh release create --target <sha>` needs the commit on GitHub.
- Found: the v0.2.1 GitHub release is still a draft with no assets and no tag. V3's `gh release create`
  stopped before the upload finished. I left that draft as it is. 0.2.2 is the next release and includes
  everything that was in 0.2.1.

## Not verified

- The tag points at the task/V4 version-bump commit, not a merge commit on main. The runner merges after this
  session ends, as it did for V2 and V3.
