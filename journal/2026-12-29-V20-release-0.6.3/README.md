# V20: release 0.6.3

- Bumped the version the same places V2-V19 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.6.3, build 20) and
  `android/app/build.gradle.kts` (0.6.3, versionCode 20).
- Why 0.6.3, a patch, not a minor: V8's rule. Only fixes since 0.6.2.
- Fixes in shared code, so they reach the iPhone and iPad app:
  - B153: held upright with Portrait mode on, a Host's desktop as tall as the screen now fits between the status
    bar (and Dynamic Island) and the docked Keyboard toolbar. Checked on the iOS 27.2 Simulator only.
    See `journal/2026-12-29-B153-iphone-upright-clear`.
  - B152: lumen asks a Host on the local network for no Wi-Fi priority mark. After a Wi-Fi roam, the Client's
    packets were held about 5 s (median 5.00 s before, 1.21 s after). Measured on the T490 Linux laptop only.
    See `journal/2026-12-29-B152-no-wifi-mark`.
  - B150: the words on the phone's greyed-out blue Pair button can be read in light and dark. This closes an
    item 0.6.2 listed as open. See `journal/2026-12-29-B150-phone-greyed-out-blue`.
  - B148a's shared pan code (a zoomed-in desktop's top and bottom rows can be moved clear of the bars) should now
    apply on an upright iPhone too, because B153 sets the clear part there. This is from reading the code; it
    has not been tried on iOS.
- Android only, not released, version number only: B148a (upright), B148b (sideways, fits above the docked
  Keyboard toolbar) and B154 (sideways, fits beside the navigation bar).
- Tests, scripts, research, nothing a user sees: B149 (Pairing PIN off the command lines of three test scripts),
  B151 (the control_gap test's setup race; no product code changed), T193, T194, R74, R75.
- Known, open, in this release, as worded in V19's journal:
  - T191's open point: on macOS, leaving fullscreen with the green button in the first 3 s after opening puts
    lumen back in fullscreen.
  - B54: after Disconnect, the Host list says "streaming to someone" though nobody is.
  - B86: Found nearby is empty (the person's report).
  - B67: closing the window on Wayland crashes lumen. Desktop only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts do not apply. The
  release is `scripts/release.sh 0.6.3` (docs/release.md), in the same order as V18 and V19: dry run, then
  `agent-runner done`, then the real run in the foreground, then `gh release view v0.6.3` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.

## Checks

- `cargo test --locked --workspace` at 0.6.3: 1145 passed, 0 failed, 17 ignored.
- `scripts/release.sh --dry-run 0.6.3`: built the IPA; altstore-source.json names 0.6.3; the IPA's Info.plist
  says 0.6.3, build 20, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52612770188 on main e1ac88d1, the same code without the version bump: macOS tests passed,
  including B151's control_gap test, which failed in V19's CI. Windows tests passed, and the app run on Windows
  passed.
  - The macOS .dmg job failed. GitHub gave it no macOS machine in 15 minutes ("The job was not acquired by
    Runner of type hosted"), so the run as a whole shows as failed. Not run again: no .dmg is in this release.

## Not verified

- The macOS .dmg build at this commit. It last passed in run 52536939416 on task/B151.
- The upload itself: this journal is committed before the real run. The session's `finish` line says how it
  went.
- The 0.6.3 IPA was not installed on an iPhone or iPad.
- B153 on a real iPhone, on an iPad, or on an iPhone without a Dynamic Island.
- B152 on an iPhone or iPad, with Apollo, or on a busy Wi-Fi.
- B150 on a real phone.
- The tag points at the task/V20 commit, not a merge commit on main, as before.
