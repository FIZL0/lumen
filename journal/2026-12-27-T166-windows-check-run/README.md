# T166: the first Windows check run on GitHub failed before the script started

Outcome: the check has not passed yet. The first run on GitHub's real Windows, 2026-12-27, failed in the CI step before `scripts/windows-check.ps1` started. Nothing about lumen on real Windows is known yet. The fix is in this branch; the follow-up is T169.

## What happened

- `gh workflow run ci.yml -R FIZL0/lumen --ref main -f windows_check_only=true` ran on main (04d62cc): https://github.com/FIZL0/lumen/actions/runs/52215871079
- lumen.exe and the test host built, which took about 9 minutes.
- The step "Check it" looked for the test host in `target\release\deps`. Rust 1.101.0 on the runner puts it in `target\release\build\lumen-app/<hash>\out`, so the path did not exist and the step stopped.
- There was no windows-check artifact and no pictures.

## What changed

- `.github/workflows/ci.yml`: the step asks cargo for the test host's path (`--message-format json`) instead of guessing it.
- `scripts/windows-package.ps1` (new): puts lumen.exe in one folder with the FFmpeg DLLs it needs, the Visual C++ runtime DLLs it names, and FFmpeg's licence. Then it starts `lumen.exe --help` there with only Windows on PATH.
- The Windows check job uploads that folder as artifact `lumen-windows` after the check, also when the check fails. The spec review asked for this order: packaging first would have skipped the check whenever packaging failed.

## Checked here

- actionlint passes on `ci.yml`.
- `scripts/windows-package.ps1` parses in the PowerShell container.
- Cargo's JSON, read by PowerShell, gives exactly one path (Linux, cargo 1.99).
- The copying part of `windows-package.ps1` ran in the PowerShell container on Linux, with slashes converted, a stand-in vswhere and a stand-in VC runtime. It used T162's GNU lumen.exe and BtbN's FFmpeg 8.1. It copied avcodec-62, avformat-62, avutil-60 and swresample-6, and left out avdevice, avfilter and swscale.
- That folder's `lumen.exe --help` printed under Wine and exited 0. The control, the exe alone without its DLLs, exited 53.
- The fixed job has not run on GitHub. Agents cannot push a branch here, so it can only run after this is merged. That is why the follow-up exists.

## Not verified

- The fixed CI step and `windows-package.ps1` on GitHub's Windows. Why: the branch is not pushed. Follow-up T169.
- That the Visual C++ runtime folder is found on GitHub's Windows.
- The DLL list of the MSVC lumen.exe. Only the GNU exe was tried, under Wine.
- Every step of `scripts/windows-check.ps1` on real Windows, and the pictures (icons, spinner, Stream). The script has never run through. Why: the first run stopped before it started. Follow-up T169.
- The `lumen-windows` artifact opened by a person on a Windows computer without the VC runtime. Why: no run has produced the artifact yet. Follow-up T169.
