# F58: unsigned macOS .dmg in the manual CI workflow

Task F58: an unsigned macOS .dmg in the manual CI workflow.

## What I did

- `scripts/macos-dmg.sh` (new) packs a built binary into `lumen.app`. It writes an Info.plist with the version from
  Cargo.toml, `NSLocalNetworkUsageDescription` and high-resolution. It copies every non-system dylib the binary
  loads, recursively (Homebrew's FFmpeg and its dependencies), into `Contents/Frameworks`, and rewrites the load
  paths with otool + install_name_tool to `@executable_path/../Frameworks`. It ad-hoc signs (`codesign -s -`). Apple
  Silicon needs a signature to run code after install_name_tool; this is not Developer ID signing. The script fails
  if any file still loads from outside the app. Then hdiutil creates a UDZO .dmg with `lumen.app` and an
  /Applications link, and verifies it.
  I chose my own otool/install_name_tool over dylibbundler: no extra `brew install`, and the script also runs on a
  Mac without Homebrew.
- `.github/workflows/ci.yml`: new job `macos-dmg` on `macos-latest`. It does a release build with brew's ffmpeg, runs
  the script, then mounts the .dmg and runs the app for 10 s with `DYLD_PRINT_LIBRARIES`. It fails if the app exits
  or loads a library from /opt/homebrew. It uploads the artifact `lumen-macos-dmg`. New input `macos_dmg_only` skips
  the test and app-run jobs.
- `README.md`: new macOS section with the Gatekeeper steps (right-click Open, or `xattr`).

## Tried

- I checked the last CI run (manual, 2026-12-14). GitHub refused to start any job: "recent account payments have
  failed or your spending limit needs to be increased". The workflow cannot run until billing is fixed.
- The MacBook Air (the mac shared tool) answered "lid is closed", so the script could not be run on a Mac either.

## Checked

- `bash -n` passes on the script.
- The workflow parses as YAML, with jobs `test`, `app-run` and `macos-dmg`.

## Not verified

- The workflow run itself: GitHub Actions billing blocks every job on this account.
- The script on a real Mac: otool, hdiutil and codesign exist only on macOS, and the Mac's lid was closed.
- Opening the .dmg, dragging to Applications and launching through Gatekeeper's right-click Open. This needs a person
  on a Mac.
