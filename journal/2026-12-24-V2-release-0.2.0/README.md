# V2: release 0.2.0

- lumen keeps its version in the Cargo workspace (`Cargo.toml`, with the crates' entries in `Cargo.lock`),
  `ios/project.yml` (CFBundleShortVersionString, CFBundleVersion) and `android/app/build.gradle.kts`
  (versionName, versionCode). All went from 0.1.0 to 0.2.0, and the build numbers from 1 to 2.
- Why 0.2.0 and not 0.1.1: about 150 commits landed since v0.1.0 (2026-12-22), with new features (an app picker
  in Host details, Edge menu icons, End Stream asks first, the Linux installer), so this is a minor bump under 0.x.
- There is no CHANGELOG.md, so there were no Unreleased entries to move.
- There is no release workflow either: CI (`.github/workflows/ci.yml`) does not tag or publish anything. lumen's
  release is `scripts/release.sh` (docs/release.md), run on this desktop. It builds the unsigned IPA,
  creates the GitHub release vX.Y.Z at a pushed commit, and rebuilds the FIZL0 sideloading source. I ran it
  with --dry-run first, then for real, against the pushed task/V2 commit that bumps the version.

## Not verified

- The release tag points at the task/V2 version-bump commit, not at a merge commit on main, because the runner
  merges after this session ends. That commit is on main once V2 merges.
