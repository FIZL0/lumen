# B92: the keep-awake check no longer takes the desktop's X display

Outcome: fixed in scripts/keep-awake-check.sh. The check now picks its own display number, so it cannot replace the
desktop's X11 socket. A full live run passed and left that socket alone.

## What was done

- Bug: scripts/keep-awake-check.sh started Xvfb with `-displayfd`. That walks up from :0 and replaces, then on exit
  removes, the desktop's /tmp/.X11-unix/X0. T151 fixed the same bug in scripts/desktop-check.sh.
- The script now sources scripts/desktop-check/xvfb.sh and calls `start_xvfb`, which takes a free display number from
  64 up. The cleanup stops `$xvfb_pid`.
- Reproduced before the fix: inside `unshare -rmn` with a tmpfs on /tmp and a stand-in :0 (a socket file and a lock,
  no abstract socket), the "starting Xvfb" section cut out of main's keep-awake-check.sh took display :0. The inode of
  X0 was 4 before, 10 during, and the file was gone after. FAIL.
- After the fix, the same check on the changed script: display :64, inode 4 before, during and after. PASS.
- Full live run of scripts/keep-awake-check.sh on the desktop: exit 0, all 12 steps passed, the X11 ones included.
  The inode of /tmp/.X11-unix/X0 was 26 before and after.

## Tried and failed

- None.

## Not verified

- shellcheck, not installed here. `bash -n` passes.
