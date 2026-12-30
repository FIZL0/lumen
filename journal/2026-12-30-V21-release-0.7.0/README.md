# V21: release 0.7.0

- Bumped the version the same places V2-V20 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.7.0, build 21) and
  `android/app/build.gradle.kts` (0.7.0, versionCode 21).
- Why 0.7.0, a minor, not a patch: V8's rule. A new feature reaches the iPhone and iPad app (F91).
- Reaches the iPhone and iPad app, as a new feature:
  - F91: Settings has a Command key sends choice: Super (the default, as before) or Ctrl, for a hardware keyboard,
    so Cmd+C and Cmd+V copy and paste on a Linux or Windows Host. Checked in the iPad Pro 13 Simulator only.
    See `journal/2026-12-29-F91-command-key-ctrl`.
- Computers only, not released, version number only:
  - F91 on a Mac.
  - B155: a touchpad scrolls as far on a scaled screen as on any other.
  - B157: very slow touchpad scrolling adds up instead of sending nothing.
  - B155 and B157 do not touch the iPhone app: winit 0.30.13 sends no MouseWheel events on iOS (grep of its source).
  - T191: the fullscreen retry on macOS was removed. This closes the open point listed in 0.6.2 and 0.6.3 (leaving
    fullscreen with the green button in the first 3 s put lumen back in fullscreen).
- Tests, scripts and checks only, nothing a user sees: T196 (B153's upright fit passed on the real iPhone 15 Pro
  with an Apollo Virtual display, which closes the 'Not verified' item for B153 in V20), T197, T198, T200, T201,
  R77, R78.
- Known, open, in this release, the first three as worded in V20's journal:
  - B54: after Disconnect, the Host list says "streaming to someone" though nobody is.
  - B86: Found nearby is empty (the person's report).
  - B67: closing the window on Wayland crashes lumen. Desktop only.
  - B156: on the iPhone, sound in a Stream may stay silent after Siri or a phone call (read from code, not reproduced).
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts do not apply. The
  release is `scripts/release.sh 0.7.0` (docs/release.md), in the same order as V18 to V20: dry run, then
  `agent-runner done`, then the real run in the foreground, then `gh release view v0.7.0` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.

## Checks

- `cargo test --locked --workspace` at 0.7.0: 1158 passed, 0 failed, 17 ignored.
- `scripts/release.sh --dry-run 0.7.0`: built the IPA; altstore-source.json names 0.7.0; the IPA's Info.plist
  says 0.7.0, build 21, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52684920436 on main da2f1073, the same code without the version bump: run conclusion success.
  - `app run (windows-latest)`: success.
  - `macOS .dmg (macos-15)`: success.
  - `test (macos-latest)`: success.
  - `test (windows-latest)`: success.
  - Skipped, the optional jobs: `Everyday tasks (macOS)`, `Window remembered (${{ matrix.os }})`, `Windows check`,
    `Source list (macOS)`, `UI lab (${{ matrix.os }})`.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went.
- The 0.7.0 IPA was not installed on an iPhone or iPad.
- F91 with a real keyboard on an iPad or iPhone, and on a real Mac.
- T197 (how a Stream feels on the person's own iPhone) and T198 (that iPhone over Tailscale, away from home) still
  wait for the person.
- The tag points at the task/V21 commit, not a merge commit on main, as before.
