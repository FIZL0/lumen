# V19: release 0.6.2

- Bumped the version the same places V2-V18 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.6.2, build 19) and
  `android/app/build.gradle.kts` (0.6.2, versionCode 19).
- Why 0.6.2, a patch, not a minor: V8's rule. Only fixes since 0.6.1.
- Fix in shared code, so it reaches the iPhone and iPad app:
  - B143: after a short freeze of an Apollo Host (about 1.5 s to 4.5 s), a running Stream launches Desktop again
    and comes back on a new Virtual display, instead of staying on the physical display with black bars. Only for
    Desktop or Apollo's Virtual Display app; any other app still ends up on the physical display. This closes the
    B143 item 0.6.1 listed as open. A freeze of about 1.5 to 2 s sometimes keeps the Virtual display, and lumen
    relaunches then too (a short pause). See `journal/2026-12-29-B143-short-freeze`.
- For the desktop and macOS, no download in this release:
  - B144: the words on a greyed-out blue button (Connect of an offline Host, Pair in Add a computer) can be read
    in light and dark.
  - T191: on macOS, a lumen left in fullscreen asks for fullscreen again when macOS refuses it. Its check on
    GitHub's macOS passed (third attempt of run 52503458960, on main a38f8eb6): lumen opened fullscreen beside a
    fullscreen TextEdit. macOS did not refuse in that run, so the retry itself has not been seen working.
- Android only, not released, version number only:
  - B147: held upright, a tall desktop's top shows below the status bar.
  - B146: held upright, a Portrait Stream asks for a desktop that fits above the docked Keyboard toolbar, so the
    taskbar shows.
- Tests, scripts and research, nothing a user sees: B142 (foundation.sh no longer shows the pairing PIN in the
  process list), T186, T188, T189, R71, R72, R73.
- Known, open, in this release:
  - B151: on GitHub's macOS, keys and clicks made in a gap in the link reached the Host up to 0.5 s after it, not
    0.1 s (see Checks). 0.6.1 has the same code.
  - B150: the phone's greyed-out blue Pair button is hard to read in light mode. This one IS in the iPhone app.
  - T191's open point: on macOS, leaving fullscreen with the green button in the first 3 s after opening puts
    lumen back in fullscreen.
  - B148: Android, parts of the desktop under the bars when zoomed or sideways.
  - B149: three more test scripts show the PIN in the process list for a moment.
  - B54: after Disconnect, the Host list says "streaming to someone" though nobody is.
  - B86: Found nearby is empty (the person's report).
  - B67: closing the window on Wayland crashes lumen. Desktop only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts do not apply. The
  release is `scripts/release.sh 0.6.2` (docs/release.md), in the same order as V18: dry run, then
  `agent-runner done`, then the real run in the foreground, then `gh release view v0.6.2` before `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.

## Checks

- `cargo test --locked --workspace` at 0.6.2: 1127 passed, 0 failed, 16 ignored.
- `scripts/release.sh --dry-run 0.6.2`: built the IPA; altstore-source.json names 0.6.2; the IPA's Info.plist
  says 0.6.2, build 19, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52525319220 on main 17b56c4a, the same code without the version bump: **failed** on
  macOS, in one test. The Windows tests, the app run on Windows and the macOS .dmg passed.
  - The test is `keys_and_clicks_made_in_a_gap_reach_the_host_once_in_order_and_soon_after_it`
    (crates/lumen-proto/tests/control_gap.rs, limit 200 ms). One of its three gaps took 357 ms in attempt 1 and
    524 ms in attempt 3. Attempt 2 got no macOS machine from GitHub.
  - Decision, to release all the same: crates/lumen-proto has not changed since 0.6.1, whose CI run (52482600086) passed this
    test on macOS, so nothing in 0.6.2 is known to make this
    worse than 0.6.1. The test passes 8 of 8 times on the Linux desktop.
  - Not known: whether the test is too strict for a slow shared machine, or keys really can go out late on macOS.
    Filed as B151 (critical).

## Not verified

- The macOS tests that come after control_gap (the rest of lumen-proto's, and lumen-render's, which B147 changed):
  cargo stops at the first failing test file. They pass on Linux and Windows.
- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went,
  and `gh release view v0.6.2` shows it.
- The 0.6.2 IPA was not installed on an iPhone or iPad.
- B143 on an iPhone or iPad: checked live from the Linux desktop only, and with a suspended process rather than a
  real hang of Apollo.
- T191's retry after a real refusal: not seen.
- B144's look on a real macOS or Windows window.
- The tag points at the task/V19 commit, not a merge commit on main, as before.
