# T151: the desktop check no longer takes the desktop's X display

Outcome: fixed in scripts/desktop-check.sh. The check now picks its own display number, so it cannot replace the
desktop's X11 socket. A full live run
passed and left that socket alone.

## What was done

- Bug: scripts/desktop-check.sh started its Xvfb with `-displayfd`. That walks up from :0. Where the desktop holds :0
  as a socket file only (no abstract socket, as Hyprland does), Xvfb replaced /tmp/.X11-unix/X0 with its own and
  removed it on exit. Later X11 programs on the desktop could not connect.
- New file scripts/desktop-check/xvfb.sh with `start_xvfb`. It takes the first number from 64 to 263 that has neither
  /tmp/.X<n>-lock nor /tmp/.X11-unix/X<n>. It starts Xvfb on that number and waits up to 20 s for the socket and for
  the lock to name our own process. If another server took the number meanwhile, it tries the next one. It sets
  `xvfb_pid` and `xvfb_display`.
- scripts/desktop-check.sh sources the new file and calls `start_xvfb`. The Xvfb stop step checks that the pid is set.
  It is a file of its own so that scripts/keep-awake-check.sh can use it too.
- Reproduction, only inside `unshare -rmn` with a tmpfs on /tmp, with a stand-in for the desktop's :0 (a socket file
  plus a lock):
  - Old way: Xvfb took display 0. The inode of /tmp/.X11-unix/X0 changed from 3 to 7. After exit the file was gone.
  - New way, same setup: with a lock left on 64, Xvfb took display 65. The inode of X0 was 4 before, during and after.
- Full live run of scripts/desktop-check.sh on the desktop: exit 0, every step passed, the standalone Xvfb Stream
  included. The inode of /tmp/.X11-unix/X0 was 26 before and after.
- scripts/keep-awake-check.sh line 137 has the same bug: filed as B92, not changed here.

## Tried and failed

- The first reproduction used a second Xvfb as the desktop's :0. That one also holds an abstract socket, so
  -displayfd moved on without harm and the bug did not show. The stand-in needed a socket-file-only :0.

## Not verified

- Two checks taking the same number at the same moment. The code for it (the lock must name our own process, else
  the next number) was only read, not raced.
