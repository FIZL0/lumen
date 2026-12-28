# T171: the Windows check passed on GitHub's real Windows

The Windows check passed on GitHub's real Windows on 2026-12-28, in run https://github.com/FIZL0/lumen/actions/runs/52225284274. That run started on branch task/T169 at 125d86b2, the commit that fixed the script, and all 18 steps said "ok".

## What was done

T171 read this result instead of starting another run. The run had been started right after T169 was pushed. No code changed; only docs/checks.md and this README were edited.

## What was found

- The run covered: only lumen's window opens; the small and big window icon and the exe icon are lumen's; the spinner moves with Animation effects on and stands still with them off; the Stream starts; Match this screen asks for the screen's rate; the display is kept on during a Stream and no longer once minimized; --help prints in cmd.exe and powershell.exe.
- Pictures from the windows-check artifact, looked at: window.png (Host list, lumen's icon in the title bar and taskbar), stream.png (the Fake Host's colour bars), icon-window-1.png (lumen's icon). The spinner pictures were not opened; the script compares them itself.
- The lumen-windows artifact (about 61 MB) holds lumen.exe, avcodec-62.dll, avformat-62.dll, avutil-60.dll, swresample-6.dll, vcruntime140.dll and FFmpeg-LICENSE.txt. The FFmpeg and VCRUNTIME DLLs that lumen.exe's import table names are all there. It is downloaded from the run's page, under Artifacts, until 2027-03-28 (needs a GitHub login).
- `git diff 125d86b2 HEAD` is empty for scripts/windows-check.ps1, scripts/windows-package.ps1, .github/workflows/ci.yml and crates/lumen-app/tests/windows_check_host.rs. So the script on main is the one that passed. 35 later commits on main, some to the app itself, were not in that run.

## Not verified

- The app commits on main after 125d86b2 on GitHub's Windows. They were not rerun, because this task is about the script, and the script has not changed.
- The downloaded lumen.exe has not been started on a person's Windows computer.
