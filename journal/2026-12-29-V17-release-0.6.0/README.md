# V17: release 0.6.0

- Bumped the version the same places V2-V16 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.6.0, build 17) and
  `android/app/build.gradle.kts` (0.6.0, versionCode 17).
- Why 0.6.0, a minor, not a patch: V8's rule. A new feature that reaches the iPhone and iPad app takes a minor
  bump. F90 is one: Disconnect, which leaves a Stream and keeps the Host's app open.
- The features and fixes in shared code, so they reach the iPhone and iPad app too:
  - F90: Disconnect, in the Edge menu, the More keys panel, the Key combo prefix+D and the Cheat sheet.
  - B133: a short gap in the link no longer lowers the bitrate for good. It still never rises again once a link
    really was too slow, by decision.
  - B134: partly fixed. Frame requests go out promptly after a gap, but the Wi-Fi can still hold packets, so a
    roam can still leave the picture still for some seconds.
  - B132a: the next display Key combo goes round every display of a Foundation-Sunshine Host. Three or more
    displays are covered by unit tests only.
  - B136: two Host list messages now say things in plain words.
  - B138: horizontal scroll from a mouse or touchpad goes the right way. Two-finger touch scroll was already right
    and is unchanged.
- For the desktop. F89 is in shared code too, but it changes what people see on a computer:
  - F89: the setting "Mouse when grabbed" is Absolute, the new default, or Relative. People using Input grab today
    see the change: the pointer stays free unless the setting is Relative.
  - T172: the window opens as it was left. Checked on real Windows and macOS.
  - B131's second half is closed. The Windows test job is green, run 52410793934; it was already described in
    0.5.3.
- Android only, not released, version number only:
  - B135: the status bar is hidden in a Stream held sideways.
- Known, open, in this release:
  - B116: on macOS, leaving fullscreen in a lumen that opened fullscreen. Its first fix is on main, but GitHub's
    macOS run 52457882886 on main 042c6734 failed: the Key combo did not leave fullscreen there, and the size was
    wrong. A second fix landed on main during this release and is not in 0.6.0: it goes in the next release. macOS
    only; no macOS download in this release.
  - B141: keys and clicks lost in a gap reach the Host late.
  - B54: after Disconnect, the Host list says "streaming to someone" though nobody is.
  - B86: the person's report that Found nearby is empty.
  - B128: after an Apollo freeze, the Virtual display is lost.
  - B139 and B137: Android only, not released.
  - B140: macOS, started from Finder, shows no Tailscale computers in the Host list.
  - B67: closing the window on Wayland crashes lumen. Desktop only.
  - F89a: scripts/desktop-check.sh still expects relative mouse under Input grab.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts of the task do not
  apply as written. The release is `scripts/release.sh 0.6.0` (docs/release.md), in the order V6-V16 used: dry
  run, then `agent-runner done`, then the real run in the foreground, then `gh release view v0.6.0` before
  `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left alone.

## Checks

- `cargo test --locked --workspace` at 0.6.0: 1088 passed, 0 failed, 16 ignored.
- `scripts/release.sh --dry-run 0.6.0`: built the IPA; altstore-source.json names 0.6.0; the IPA's Info.plist
  says 0.6.0, build 17, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52460332745 on main 042c6734, the same code without the version bump: the tests on Windows and
  the app run on Windows passed. The run as a whole says failed, because its two macOS jobs never started (below).

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went,
  and `gh release view v0.6.0` shows it.
- The 0.6.0 IPA was not installed on an iPhone or iPad.
- Disconnect was not tapped on a real phone.
- B133 and B134 during a roam on an iPhone or iPad.
- The tests and the .dmg on macOS: GitHub had no macOS machine for the two jobs of run 52460332745 ("The job was not
  acquired by Runner"), and the MacBook Air does not answer. T184 is open for the tests on macOS.
- The tag points at the task/V17 commit, not a merge commit on main, as for V2-V16.
