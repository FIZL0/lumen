# T162: lumen on a real Windows computer, split into three parts

Outcome: the check did not run on a real Windows computer with a graphics card. The parts that could run ran under Wine on this desktop and passed. GitHub's real Windows has a script and a CI job written, but they have not run yet (follow-up T166). The rest needs a person on a real Windows computer with a graphics card.

## Why it was split

The task was to run the check on a real Windows computer with a graphics card, with every machine reachable. None was usable:

- The only Windows computer on the tailnet is a work laptop. It was offline, ssh timed out, and it is not for testing. Nothing was run on it.
- A second machine did not answer ssh.
- The other machines run Linux, macOS or iOS.
- The Windows VM may only be streamed from.

So the check was split: Wine on this desktop (done, passed), GitHub's real Windows (script and CI job written, not run), and the rest by a person.

## The exe

- A release `lumen.exe` for `x86_64-pc-windows-gnu`, cross-built with FFmpeg. `FFMPEG_DIR` pointed at the BtbN `ffmpeg-n8.1-latest-win64-lgpl-shared-8.1` include and lib folders, plus the d3d stubs from `scripts/check-targets.sh`.
- It links. Its PE subsystem is 2 (Windows GUI).
- It is not an exe from a release. Releases ship no `lumen.exe`, so it was built here for this check.

## Wine on this desktop (passed)

`scripts/windows-wine-check.sh` takes `keys` or `clipboard`, then the Client exe and the FFmpeg binary. It runs headless sway and a throwaway Wine prefix (wine-11.23).

`keys`, against a Test host, all passed:

- The Host got A, Super, T with Super, Tab with Alt, and Esc.
- A key held for 2 s gave 40 presses.
- A second `WH_KEYBOARD_LL` hook, installed before lumen's, saw 4 key events before the Stream (the control) and 0 during it. So lumen's hook takes the keys before the system would.
- The screen was set to 75 Hz. The log says `fps=75 screen_millihertz=75000` with Match this screen.
- The Stream asked for 4:4:4. The Full stats say "H.264 (ffmpeg-software)" (`wine-keys-stats.png` in this folder).
- D3D11VA is refused under Wine, so this does not show a graphics card falling back to software for 4:4:4.

`clipboard`, against the Apollo test host, passed:

- Win+R opened Run on the Host. Text was typed into Notepad there, then Ctrl+A and Ctrl+C.
- lumen's window was left.
- A small Win32 program read exactly the text `wine copy 2617` from Wine's clipboard. It was not there before (`wine-copied-text.png` in this folder).
- After the run, the Client's Pairing with the Apollo test host was removed and Apollo was stopped.

## Written, not run: GitHub's real Windows

- `scripts/windows-check.ps1`, `crates/lumen-app/tests/windows_check_host.rs` (an ignored test that plays the Host), and the CI input `windows_check_only`.
- On real Windows, the script checks: a double-click opens only lumen's window (every new window is watched every 5 ms, with a stand-in console tailscale.exe and a control); the icons against `assets/icon/lumen-256.png`; the spinner with Animation effects on and off; the Stream frame rate at Match this screen; `powercfg /requests` lists lumen.exe during the Stream and not once its window is minimized; and `--help` in a cmd and a PowerShell window is read back from the console.
- Checked here only: the script parses and its C# compiles in the PowerShell container. The host test ran on Linux, and `lumen live-check` streamed from it (156 frames). actionlint passes.
- `git push` is fenced for agents, so CI could not run from this branch. The follow-up is T166: run the check once T162 is on main, and look at the pictures in the windows-check artifact.

## Found

- Input grab is Off by default. On a real Windows computer, turn it on first (Settings > Input, or fullscreen with that choice) before trying Win and Alt+Tab. The older by-hand check did not say so. With it off, Win+R in the clipboard run sent only R.
- The Stream frame rate is 60 by default, not Match this screen.

## Failed along the way

- Clipboard runs 1 and 2 had Virtual display on, so Run opened on the Host's other display.
- Two runs failed at Pairing. Apollo's web page timed out just after boot. Then the PIN was refused after that unfinished Pairing. The next try worked, as in T137.
- One clipboard run had Input grab off.
- The first frame rate run failed, because the check left the Stream at 60.
- The first Linux run of the host test failed because lumen was still compiling.

## Not verified

- Everything in `scripts/windows-check.ps1` on real Windows. Why: it has not run yet. Follow-up T166.
- The hardware decoder's name (D3D11VA). It needs a graphics card on Windows.
- That Windows itself does not act on Win and Alt+Tab from a real keyboard. Injected keys pass lumen's hook on purpose, so CI cannot show this.
- That the screen really stays on past the timeout, on a real monitor.
- The MSVC exe. Only the GNU exe ran, under Wine.
