# T84: run F58's macOS .dmg CI check

## What I did
- Dispatched the CI workflow on main with macos_dmg_only=true via `gh workflow run ci.yml --ref main -f macos_dmg_only=true` (origin/main has F58's macos-dmg job). Run: https://github.com/FIZL0/lumen/actions/runs/50224011641
- The macOS .dmg job failed in 3 s, not started: "The job was not started because recent account payments have failed or your spending limit needs to be increased." Same as the 2026-12-14 run. The app-run and test jobs were skipped as intended by the input.
- Tried the fallback of running scripts/macos-dmg.sh on the MacBook Air (the `mac` shared tool): scripts/mac-tool.sh says "the Mac's lid is closed", so the tool is not available and I did not use the Mac.
- T37 already asks the person to fix GitHub billing (BLOCKED, under Needs you). So T84 is blocked with --after T37 rather than a second billing ask: once T37 lands, Actions runs again and this check can be dispatched.

## Not verified
- The macOS .dmg CI job itself: GitHub Actions billing refuses every job on the account (run 50224011641).
- scripts/macos-dmg.sh on a real Mac: the MacBook Air's lid was closed (mac tool missing).
- Opening the .dmg and launching lumen.app through Gatekeeper: needs a person on a Mac.
