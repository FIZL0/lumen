# V15: release 0.5.2

- Bumped the version the same places V2-V14 did: the Cargo workspace (`Cargo.toml`, the 7 crate entries in
  `Cargo.lock` via `cargo update --workspace --offline`), `ios/project.yml` (0.5.2, build 15) and
  `android/app/build.gradle.kts` (0.5.2, versionCode 15).
- Why 0.5.2, a patch, not a minor: V8's rule. A new feature that reaches the iPhone and iPad app takes a minor
  bump, and fixes alone take a patch. Since 0.5.1 there are only fixes. F88 is filed as a feature, but it only changes
  the words of the Cannot Connect alert, so it counts as a fix.
- The fixes in the app, so they reach the iPhone and iPad app:
  - B124: a connect right after a failed one waits for the Host to let go of the first try's Held session, at most
    15 s, then works. The person can end the wait. This was missing from 0.5.1.
  - B125: within one connect, the RTSP sequence number goes on over the tries of one key, so no AES-GCM nonce is
    used twice. 0.5.1 listed it as open.
  - F88: when an Apollo Host refuses a Stream with 403 Permission denied, the Cannot Connect alert says how to allow
    this device on Apollo's web page (PIN, edit this device, Launch Apps, save). Other refusals keep their text, and
    the log keeps the technical reason.
- Desktop only, so the iPhone and iPad IPA does not change:
  - B129: colours were washed out on HDR-capable Wayland desktops (Settings and the Stream). The surface now picks an
    8-bit format first.
- The rest is checks and tooling:
  - T52: one-time PIN pairing (One-time PIN) on a real Apollo Host.
  - T58: Apollo checks.
  - T59: a busy-computer restart and the App row on Apollo.
  - T93: the Portrait notice on Apollo.
  - T127 and T132: the T490 opening cost.
  - T46 is closed, replaced by T116.
- Known, open, in this release:
  - B127: on Linux Wayland, text copied on an Apollo Host without a copy Key combo is overwritten by this computer's
    older text when the person comes back to the Stream window (Clipboard sync).
    Desktop only. Its fix landed on main during this release and is not in 0.5.2: it goes in the next release.
  - B128: after an Apollo Host froze for about 25 s, the Stream comes back on the Host's physical display, not the
    Virtual display.
  - B116: on macOS, a lumen that opens fullscreen loses its remembered window size (see Window state). Desktop only.
  - B67: closing the window on Wayland crashes lumen. Desktop only.
  - B131, found by this release's CI run: on Windows, a connect right after a failed one can still fail with os error
    10053, when the Host lets go of the Held session at once. `closed_unread` in `held_session.rs` does not count
    ConnectionAborted. The release was not held for it: the error is a Windows one, and there is no Windows download.
- No CHANGELOG.md and no release workflow (ci.yml is manual and only tests), so those parts of the task do not
  apply as written. The release is `scripts/release.sh 0.5.2` (docs/release.md), in the order V6-V14 used: dry
  run, then `agent-runner done`, then the real run in the foreground, then `gh release view v0.5.2` before
  `finish`.
- Only the iPhone and iPad IPA is released. Desktop and Android get only the version number.
- The v0.2.1 draft on GitHub was left alone.

## Checks

- `cargo test --locked --workspace` at 0.5.2: 1029 passed, 0 failed, 15 ignored.
- `scripts/release.sh --dry-run 0.5.2`: built the IPA; altstore-source.json names 0.5.2; the IPA's Info.plist
  says 0.5.2, build 15, io.github.fizl0.lumen.
- CI (`ci.yml`) run 52396979722 on main eacc0885, the same code without the version bump:
  the app run on Windows and the macOS .dmg passed. The Windows test job failed one test (B131, above). The macOS test
  job never ran (see Not verified). So the run as a whole reads as failed.

## Not verified

- The tests on macOS. GitHub had no macOS machine for the job, twice ("The job was not acquired by Runner of type
  hosted"). The MacBook Air answered ssh later, but its shared tool was not free (screen locked), so it was not used.
  The last macOS pass is run 52277294653, before 0.5.1. The release was not held for it: it has no macOS download.
- The rest of the Windows tests: that job stopped at the failed test's file, so the test files after it did not run.
- The upload itself: this journal is committed before the real run. The session's `finish` line says how it went,
  and `gh release view v0.5.2` shows it.
- The 0.5.2 IPA itself was not installed on an iPhone or iPad.
- F88's alert against a real Apollo Host's refusal, and on real phones. The Apollo steps are read from Apollo's source
  only.
- B124 on a phone or against a real Apollo Host. The live check was on a Test host (Sunshine), not Apollo. The
  connecting screen during the wait was not looked at.
- B125 on a phone or against a real Apollo Host. Apollo was only read. A real Host that refuses 4:4:4 and then takes
  4:2:0 was not run; only the mock Host did that.
- The tag points at the task/V15 commit, not a merge commit on main, as for V2-V14.
