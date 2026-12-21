# T90: the unsigned IPA is on iphone192

Done: lumen's unsigned IPA was built from main and sent to iphone192 with Taildrop. No code changed.

Not verified: that the file was saved on the phone, and that this IPA installs and runs. It is unsigned, so the person signs it themself. T69 ran an earlier Linux-built IPA through the whole phone check the same day.

## What was done

- Built from main at 806dae2 with `scripts/iphone-check.sh build`, 2026-12-21 13:45 (-0500).
- The Mac did not answer, so the build used the Linux path: `scripts/build-ios-linux.sh`, iOS SDK 27.1.
- The sign step was skipped, as asked. The IPA is in `target/iphone-check/Lumen.ipa`. It is git-ignored and not committed.
- `tailscale file cp target/iphone-check/Lumen.ipa iphone192:` ran once, to that phone only, and exited 0. iphone192 was online.
- `agent-runner notify` said "Sent to 1 device", exit 0.

## Checked

- Lumen.ipa is 7,789,080 bytes. sha256 bfa7ea08a505e318cb97cb3df272f19f1c741b8e6193f9062a3516973046708e.
- The zip test is clean. It holds `Payload/Lumen.app` with Info.plist, PkgInfo and Lumen.
- The build includes the merges of F64 (F64d, 12:09), B38 (B38b, 11:50) and B39 (10:41).
- Nothing failed.
