# B91: the macOS .dmg says the oldest macOS it opens on

Outcome: the .dmg built by CI says the oldest macOS it runs on (Info.plist LSMinimumSystemVersion), and the CI job
builds on macOS 15 instead of macOS 26. Before the fix, the .dmg from main needed macOS 26.0 and said nothing about it.
Not yet checked on a real macOS 15 Mac.

The bug: CI run 51884164650 on main built lumen-0.2.4-arm64.dmg. It bundles 15 Homebrew dylibs that need macOS 26.0.
lumen's binary says 11.0, and Info.plist had no LSMinimumSystemVersion.

## What was done

- scripts/macos-min-version.sh (new): `needed` prints the highest minos among the Mach-O files in lumen.app.
  `check` lists each file's version and fails when Info.plist has no LSMinimumSystemVersion or a file needs a newer
  macOS. It uses otool on macOS and llvm-objdump on Linux.
- scripts/macos-dmg.sh: writes Info.plist after bundling, with the needed version as LSMinimumSystemVersion, then runs
  the check, so a mismatch fails the build.
- .github/workflows/ci.yml: the job macos-dmg moved from macos-latest (macOS 26) to macos-15.
- README.md, "macOS": says the app needs macOS 15 or later.

Both options were done. Homebrew's libraries are built for the runner's macOS, so an older runner is a one-line change
that really widens support. Pinning macos-15 also stops macos-latest from raising the minimum unnoticed. macos-15 is
the oldest macOS that Homebrew publishes arm64 ffmpeg libraries for (its API lists arm64_golden_gate, arm64_tahoe and
arm64_sequoia). GitHub's runner-images README lists macos-15 as an arm64 label.

## Check results

Before the fix, on main's artifact (unpacked with 7z), `scripts/macos-min-version.sh check` failed, exit 1:

    the files need macOS 26.0; Info.plist says nothing
    Info.plist has no LSMinimumSystemVersion

Capture: [before-main-artifact.txt](before-main-artifact.txt).

After the fix, on Linux: scripts/macos-dmg.sh ran against Homebrew's real arm64_sequoia libraries (ffmpeg 9.1 and its
dependencies), with the lumen binary from the CI artifact. Stand-ins: llvm-otool as otool, llvm-install-name-tool as
install_name_tool, plistutil for plutil, and codesign and hdiutil stubbed. The same 15 dylibs were bundled, all with
minos 15.0. Info.plist says 15.0, and the script exited 0. Changing Info.plist to 14.7 makes the check fail, as it
should.

Capture: [after-macos15-libraries.txt](after-macos15-libraries.txt).

## Tried and failed

- Running the CI workflow on this branch: it needs the branch on GitHub, and the git fence refuses `git push` in this
  session.
- The MacBook Air did not answer ssh (scripts/mac-tool.sh, exit 69).

## Not verified

- The CI run with macos_dmg_only=true on the new job, and the check on its artifact. This is follow-up task T150, filed
  after B91; it can run once this is on main. It covers the real macOS otool, bash 3.2, codesign, hdiutil, and lumen
  starting on macOS 15.
- What a macOS older than 15 shows when opening the app. No such Mac is here. The README's "an older macOS says so and
  does not open it" follows from LSMinimumSystemVersion; it was not seen.
