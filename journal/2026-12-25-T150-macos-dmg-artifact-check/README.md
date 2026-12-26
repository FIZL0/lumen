# T150: the CI-built macOS .dmg passes the check after B91

Outcome: passed, no fix needed. Nothing in the product changed. The .dmg from CI on main says it needs macOS 15.0, and
its bundled files all need 15.0 or older, as B91 intended.

## What was done

- Ran `gh workflow run ci.yml -R FIZL0/lumen --ref main -f macos_dmg_only=true` on main at 15e1334 (the B91 commit).
  Run: https://github.com/FIZL0/lumen/actions/runs/51887595347
- Job "macOS .dmg (macos-15)" succeeded in 2m30s on runner image macos-15-arm64. The other jobs were skipped, as the
  flag asks.
- The step "Bundle lumen.app into a .dmg" printed "the files need macOS 15.0; Info.plist says 15.0".
- The step "Open the bundled app for 10 s" passed: lumen was still running after 10 s and loaded no library from
  Homebrew's folders.
- Downloaded the artifact lumen-macos-dmg: lumen-0.2.4-arm64.dmg, 28671746 bytes, sha256
  e1cde59f511cea0bbc4275b49d0c3c984df89e2a2c64fbbed0dc442f15915b19.
- Unpacked it with 7z on Linux and ran `scripts/macos-min-version.sh check lumen.app`. It exited 0:
  - lumen's binary needs 11.0.
  - All 15 bundled dylibs need 15.0.
  - Info.plist LSMinimumSystemVersion is 15.0.

Capture: [check-output.txt](check-output.txt).

## Tried and failed

- None.

## Not verified

- What the window shows on macOS 15. The CI step only checks that the app keeps running, and takes no picture.
- What a macOS older than 15 shows when opening the app. No such Mac is here.

This closes the first item under B91's "Not verified" (real macOS otool, bash 3.2, codesign, hdiutil, and lumen starting
on macOS 15).
