# V3: release 0.2.1

- Bumped the version the same places V2 did: the Cargo workspace (`Cargo.toml`, crate entries in `Cargo.lock`
  via `cargo update --workspace --offline`), `ios/project.yml` (0.2.1, build 3) and
  `android/app/build.gradle.kts` (0.2.1, versionCode 3).
- Why 0.2.1, a patch: since v0.2.0 (earlier today) only fixes and test tooling landed: B79 (Paste as typing
  paced so a Linux Host loses no keys), B80 (Streams from Apollo get audio as well as video), B81 (pin.sh
  grants the right Client), plus checks and docs (T116-T119, T48, T59, D9, C10). No new features.
- No CHANGELOG.md and no release workflow, as V2 found. The release is `scripts/release.sh` (docs/release.md):
  dry run first, then the real run.
- `git push` is fenced in this session, and `gh release create --target <sha>` needs the commit on GitHub,
  so the real release runs after `agent-runner done` has pushed task/V3.

## Not verified

- The tag points at the task/V3 version-bump commit, not a merge commit on main: the runner merges after this
  session ends (same as V2).
