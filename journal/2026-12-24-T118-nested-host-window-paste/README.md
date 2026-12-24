# T118 Paste as typing from lumen's window into the nested Host

Result: failed. Paste as typing, started from lumen's window by its Key combo, lost runs of characters on a Linux Host with a uinput keyboard. Of 13 runs that got to the paste, 5 came out byte for byte identical and 8 lost text. Each loss was a run of characters in a row, at a different place each time: 16 to 22 characters in most runs, 108 bytes in one. Filed as B79 ("Paste as typing loses runs of characters on a Linux Host with a uinput keyboard").

## What was done

T117 pasted through the `soft_keyboard_live` example, not through the lumen window. B44 checked the window's Key combo only on the Test host, which types through X11, not through uinput. T118 runs the window path on the nested Host.

`scripts/nested-host/window-check.sh` has two sides.

The Host side is check.sh's: a headless sway with grab-only.so, and a second Sunshine on base port 61989 that captures that sway. It runs `cat > out.txt` in a foot terminal, with echo on, so the screenshot shows the text.

The Client side is a second headless sway in its own short runtime folder under `$XDG_RUNTIME_DIR` (named lnw.XXXXXX, deleted at the end). Only the virtual keyboard of `scripts/desktop-check/vkbd.py` runs there. It is a Wayland protocol, not uinput. The script reuses `start_sway`, `start_device` and `feed` from session.sh.

First, lumen (target/release/lumen) pairs a fresh Client identity and opens a first Stream with no input (`lumen live-check`). The PIN is entered through Sunshine's web API. Sunshine makes its uinput devices then, and the Host sway grabs them. Next, the text goes into that sway's clipboard with wl-copy. The whole file is copied, its last newline included, which Paste as typing types as Enter. Then `lumen connect 127.0.0.1:61989` opens lumen's window with the Stream (1280x720, 30 fps, no audio). The virtual keyboard presses Ctrl+Alt+Shift+V, and out.txt is compared with cmp. The script takes grim screenshots of the Client sway, before.png and after.png. With `NESTED_HOST_LOG_LEVEL=debug` it prints how many key packets Sunshine logged.

grab-only.c got a read() hook, and a close() hook so that a reused descriptor number is not taken for a device. When the kernel drops events of a grabbed device, the hook prints "grab-only: SYN_DROPPED on fd N". The events still go to sway unchanged.

The text is the same as T117's: 179 bytes, five lines, capitals, every ASCII symbol, a tab and trailing spaces. It is 456 key packets of text. Sunshine logged 462 in all. The other six are the Key combo's modifiers and their releases.

## Runs

13 runs got to the paste (runs 2 to 14). 5 passed. 8 lost text. Once a run lost 108 bytes, everything after line 2. The other losses were runs of 16 to 22 characters. For example, "grep -v x > /dev/null" became "gre", and "Last line: MiXeD 012" became "La" followed by "3456789.".

After the review fixes (the runtime folder is now made after the EXIT trap is set), run 15 checked the script again. It failed the same way, with a SYN_DROPPED line and all 462 key packets logged, and cleaned up after itself. The counts above and in docs/checks.md are of runs 2 to 14.

## Cause

Sunshine logged all 462 key packets in each run where they were counted (runs 4 to 14, with `NESTED_HOST_LOG_LEVEL=debug`; runs 2 and 3 ran at info level), the passing ones and the failing ones alike. So lumen sent everything, and Sunshine received everything.

With the read() hook (runs 9 to 14), every failed run (11, 13 and 14) printed SYN_DROPPED lines, and every passed run (9, 10 and 12) printed none. lumen sends all of a paste's key packets at once. Sunshine writes them to its uinput keyboard within the same millisecond. The kernel's evdev buffer for the device fills before sway reads it, and the events in it are dropped.

Any compositor on a real Linux Host can be this slow, so this is a real bug, not a test artefact. T117's example path passed 3 of 3, but its runs had no window decoding a Stream at the same time. Here the 4:4:4 Stream is decoded in software on the same machine, which may have made the Host sway slower to read.

B79's fix idea is to pace Paste as typing's key packets.

## How to run

```
cargo build --release --locked -p lumen-app --bin lumen
NESTED_HOST_LOG_LEVEL=debug scripts/nested-host/window-check.sh [work-dir]
```

It prints PASS and exits 0 when the texts match.

## What failed on the way

1. The first client runtime folder was inside the work folder. The path made sway's IPC socket name too long ("Socket path won't fit into ipc_sockaddr->sun_path"). sway crashed, and vkbd could not connect. The runtime folder is now a short one under `$XDG_RUNTIME_DIR`.
2. The EXIT trap's `wait` on the killed lumen returned 143. `set -e` took that as a failure, so the trap ended early. It left the Host sway, Sunshine, the Client sway, vkbd and wl-copy running. They were stopped by their pids. The trap now runs with `set +e` and keeps the script's exit status. That run's runtime folder (/run/user/<uid>/lnw.vzdkDY, a few sockets) was left in place, because agents delete only inside their own worktree. It goes at logout.

## Files

- copied.txt: the text copied.
- failed-run-output.txt: run 13's script output, with the grab lines, the SYN_DROPPED line and the diff against copied.txt.
- failed-run-typed-on-host.txt: run 13's text as the Host's `cat` saved it. It lost " -la | grep -v x > /dev/null", the newline after it and the "La" of the next line, so lines 4 and 5 ran together.
- failed-run-window.png: run 13's lumen window. It shows the Host terminal with "echo "$HOME" && ls st line: MiXeD 0123456789." on line 4.
- passed-run-output.txt: run 12's script output, with no SYN_DROPPED line and PASS.
- passed-run-window.png: run 12's lumen window.

## After the runs

- Port 61989 is free.
- Only the 5 libvirtualhid devices of the person's own Sunshine are left.
- No client runtime folder is left, except the one named in "What failed on the way".

## Not verified

- Whether T117's example path (check.sh) also drops keys under load. It was not run again with the new hook.
- The person's desktop getting no key press. The grab shows it, as in T117, but the person's session was not watched.
- A non-US Host layout, or Caps Lock on.
- Apollo on Windows (T58, a person's check). Windows types through SendInput, not evdev, so this loss may not happen there.
- A real Linux Host on another machine. The T490 is gone.
