# V16: release 0.5.3

- Bumped the version the same places V2-V15 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.5.3, build 16) and
  `android/app/build.gradle.kts` (0.5.3, versionCode 16).
- Why 0.5.3, a patch, not a minor: V8's rule. A new feature that reaches the iPhone and iPad app takes a minor
  bump, and fixes alone take a patch. The one feature since 0.5.2 is F78, and it is only for computers: phones and
  iPads keep the iOS 5 look. So the release is a patch.
- The fix in shared code, so it reaches the iPhone and iPad app too:
  - B132: the next display Key combo switches between a Foundation-Sunshine Host's two displays. Checked live from
    Linux, on the Foundation test host only.
- For the desktop. Some of it is in shared code that the iPhone and iPad app compiles too: B131's retry has no
  platform condition, and since B130 a text copied here after focus left is kept over a late Host text on every system:
  - F78: the desktop's 2012 Mac look. A source list with the Hosts and settings, and the chosen Host's Connect
    beside it. No app launching there.
  - B127: on Linux Wayland, Host text copied without a Key combo is put here on return, not overwritten.
  - B130: on Wayland with the data-control protocol, that text arrives while lumen's window has no focus.
  - B131: on Windows, a second connect right after a failed one works when the Host closes RTSP with 10053.
    Real Windows CI run 52410793934 is green.
- The rest is checks and tooling:
  - T79: the Foundation test host, on the T490.
  - T96: Apollo refusing input, live.
  - T181: real Wi-Fi off and on, on the T490.
  - T183: everyday tasks on an iPhone 15 Pro, the iPad Simulator, the Android emulator and Wine.
  - T185: the lock on windows-vm, which other projects share.
  - R70: the watcher look.
- Known, open, in this release:
  - B133: after a Wi-Fi roam the bitrate drops and never rises again in that Stream.
  - B134: after a roam the picture stands still for 1 to 5 s. Its fix landed on main during this release and is not
    in 0.5.3: it goes in the next release.
  - B132a: three or more displays on Foundation.
  - B138: horizontal scroll reaches the Host backwards. Read from code, not seen live.
  - B136: two Host list messages show raw technical text.
  - B135, B137 and B139: Android only. The status bar sits over the picture when sideways; the Left and Right
    hardware arrows do nothing with the Soft keyboard up; system Back does nothing in a Stream.
  - B140: macOS, started from Finder, shows no Tailscale computers in the Host list.
  - B86: the person's report that Found nearby is empty.
  - B128: after an Apollo freeze, the Virtual display is lost.
  - B116: on macOS, a lumen that opens fullscreen loses its remembered window size. Desktop only.
  - B67: closing the window on Wayland crashes lumen. Desktop only.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts of the task do not
  apply as written. The release is `scripts/release.sh 0.5.3` (docs/release.md), in the order V6-V15 used: dry
  run, then `agent-runner done`, then the real run in the foreground, then `gh release view v0.5.3` before
  `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left alone.

## Checks

- `cargo test --locked --workspace` at 0.5.3: 1052 passed, 0 failed, 16 ignored.
- `scripts/release.sh --dry-run 0.5.3`: built the IPA; altstore-source.json names 0.5.3; the IPA's Info.plist
  says 0.5.3, build 16, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52438718120 on main aa65ae4b, the same code without the version bump: passed on its
  second attempt. That is the tests on Windows and macOS, the app run on Windows and the macOS .dmg. In the first
  attempt the .dmg job never started, because GitHub had no macOS machine for it; only that job was run again.

## Not verified

- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went,
  and `gh release view v0.5.3` shows it.
- The 0.5.3 IPA itself was not installed on an iPhone or iPad. T183 ran main before B132 on the iPhone 15 Pro, at
  version 0.5.2.
- B132 from an iPhone or iPad, and on a real Host with two physical monitors.
- F78's look in a real window on macOS and on real Windows.
- The tag points at the task/V16 commit, not a merge commit on main, as for V2-V15.
