# T84: run F58's macOS .dmg CI check

**Outcome: the check passed on 2026-12-25.** CI run https://github.com/FIZL0/lumen/actions/runs/51884164650 (main d4d8044, `macos_dmg_only=true`) built the .dmg on macos-26-arm64 in 5m22s. Artifact `lumen-macos-dmg`: `lumen-0.2.4-arm64.dmg`, 28,253,604 bytes, sha256 6f3e01c2e848cc03a265f302b7815e981db7b34401d02cf1d2c6759021352273. Finding: the bundled libraries need macOS 26, so the app may not start on older Macs. Follow-up: B91.

## 2026-12-25 attempt (passed)
- T37 had landed, so GitHub Actions started jobs again. Dispatched the workflow on main d4d8044 with `gh workflow run ci.yml --ref main -f macos_dmg_only=true`.
- Attempt 1 failed after 15 min without starting: "The job was not acquired by Runner of type hosted even after multiple attempts". GitHub was short of macOS arm64 runners; not billing, not our code. `gh run rerun 51884164650 --failed` ran it again.
- Attempt 2 passed. Log: 15 dylibs bundled from Homebrew; codesign says lumen.app is "valid on disk" and "satisfies its Designated Requirement"; hdiutil verify says the image checksum is VALID; the app opened from the mounted .dmg stayed up for 10 s and loaded no library from /opt/homebrew or /usr/local. The install_name_tool "will invalidate the code signature" warnings are expected; the script signs again after.
- Downloaded the artifact and unpacked it with 7z: lumen.app (Info.plist version 0.2.4, icon lumen.icns, 15 dylibs in Frameworks) and the Applications link are there.
- Finding: all 15 bundled dylibs have minimum macOS (minos) 26.0 (`llvm-objdump --macho --private-headers`), because Homebrew's bottles are built for the runner's macOS. The lumen binary says 11.0, and Info.plist has no LSMinimumSystemVersion. README.md's macOS section names no minimum and mentions macOS 15+. So on a Mac older than macOS 26 the app may fail to start, with nothing telling the user why. Not tested on an older macOS. Follow-up: B91.
- The MacBook Air did not answer ssh (scripts/mac-tool.sh, exit 69), so it was not used.

## 2026-12-17 attempt (billing blocked)

## What I did
- Dispatched the CI workflow on main with macos_dmg_only=true via `gh workflow run ci.yml --ref main -f macos_dmg_only=true` (origin/main has F58's macos-dmg job). Run: https://github.com/FIZL0/lumen/actions/runs/50224011641
- The macOS .dmg job failed in 3 s, not started: "The job was not started because recent account payments have failed or your spending limit needs to be increased." Same as the 2026-12-14 run. The app-run and test jobs were skipped as intended by the input.
- Tried the fallback of running scripts/macos-dmg.sh on the MacBook Air (the `mac` shared tool): scripts/mac-tool.sh says "the Mac's lid is closed", so the tool is not available and I did not use the Mac.
- T37 already asks the person to fix GitHub billing (BLOCKED, under Needs you). So T84 is blocked with --after T37 rather than a second billing ask: once T37 lands, Actions runs again and this check can be dispatched.

## Not verified
- The lumen window's look on a real Mac: needs a real Mac. T86 is the open task that opens it on the MacBook Air and screenshots the Host list.
- Opening the .dmg and launching lumen.app through Gatekeeper: needs a real Mac (T86).
- Whether it starts on macOS older than 26: no such Mac here. Follow-up B91.
