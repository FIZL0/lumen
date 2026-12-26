# B90: lumen.exe opens no console window on Windows

Outcome: a release lumen.exe for Windows is built as a windowed program, so no console window opens beside the app.
Under Wine, `lumen.exe --help` still prints when run from cmd in a terminal, and output sent to a file goes there.
Not yet checked on real Windows.

## What was done

- crates/lumen-app/src/main.rs: windows_subsystem = "windows" in release builds. Debug builds keep the
  console, for the log.
- crates/lumen-app/src/console.rs (new): at start, attach to the parent's console (AttachConsole). Stdout
  and stderr already sent to a file or pipe are kept. Missing ones are opened on CONOUT$.
- Side effect, found and handled: a windowed program that starts a console program makes Windows open a
  console window for it. lumen asks the tailscale CLI for Hosts (crates/lumen-proto/src/discover.rs), and
  the UI lab runs agent-runner (crates/lumen-app/src/lab/prompt.rs). Both now start with CREATE_NO_WINDOW.
- scripts/windows-console-check.sh (new): cross-builds, reads the subsystem with objdump, and runs
  commands from cmd.exe in a terminal under Wine.
- crates/lumen-app/tests/windows_console.rs (new): test objdump_subsystem_gui runs that script. It is
  #[ignore]d because it takes minutes and needs MinGW and Wine. Run it with:
  cargo test -p lumen-app --test windows_console -- --ignored
- README.md: how to make the terminal wait for the output.

## Check results

Before the fix, on main at 39d10bc (release, x86_64-pc-windows-gnu, --no-default-features), the script failed:

    FAILED windowed program: Subsystem 00000003 (Windows CUI)

exit 1. After the fix, the same script gave:

    ok windowed program
    ok --help prints in the terminal
    ok live-check prints its errors in the terminal
    ok output sent to a file goes there

exit 0.

Control: with the attach call taken out, the windowed program prints nothing for `lumen.exe --help` under cmd in a
terminal, nor from a small launcher that passes no std handles. With the call, both print. So the terminal checks
prove the attach.

Tried and failed: the first "before" build ran while the code was being edited, so it picked up the edits. It was
thrown away, and built again from a clean checkout of main.

## Known limit

cmd and PowerShell do not wait for a windowed program, so the prompt returns before the output ends. `start /wait` or
`| Out-Host` waits. See README.md.

## Not verified

- On real Windows: that no console window shows beside the app, and that commands print in cmd and PowerShell. Only
  Wine was used here. AGENTS.md allows the windows-vm only as the Apollo test host.
- That no console window flashes when lumen asks the tailscale CLI. The flag is compiled for Windows but was not seen
  working. Same reason: no real Windows here.
- The release exe with FFmpeg was not linked. The exe checked was built without it.
