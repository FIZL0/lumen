# T81: the mouse and X11 in desktop-check (2026-12-17)

Goal: cover what T75 left out of the desktop group in docs/checks.md, headless, in the same sway: the mouse in a
Stream (wlrctl's virtual pointer never reached lumen's window) and input grab under X11.

## What was done

1. New `scripts/desktop-check/vpointer.py`: one persistent `zwlr_virtual_pointer_v1` (wlroots' wlr-virtual-pointer
   protocol) for the whole run. It prints "ready" once the pointer exists, runs the steps on its arguments, then reads
   more steps from stdin, one or more per line, and prints "done" after each line. Steps: `warp:X,Y`, `move:DX,DY`,
   `down:BTN`, `up:BTN`, `click:BTN`, `scroll:N`, `hscroll:N`, `wait:MS`.
2. `scripts/desktop-check.sh` starts vpointer.py before any window, fed through a fifo, and waits for "ready". The
   key part is now a function, `key_part`, which runs after the Wayland Stream. After it, the script sends 40 right and
   30 up in steps, a left click, and two wheel notches down, then checks the Host's debug log.
3. The same script runs `key_part` again for an X11 Stream: sway.conf has `xwayland enable` and writes its DISPLAY to
   a file, and lumen runs with WAYLAND_DISPLAY unset.

## What failed first

a. The task named `zwp_virtual_pointer_v1`, but sway 1.12 offers only `zwlr_virtual_pointer_manager_v1`. vpointer.py
   binds the zwlr one, and when the compositor offers none it prints what the compositor does offer.
b. Relative motion reached lumen (WAYLAND_DEBUG showed `zwp_relative_pointer_v1.relative_motion`), but no moves reached
   the Host. Every vkbd.py call removes its virtual keyboard at the end, so the seat has no keyboard. The window gets
   `wl_keyboard.leave`, and lumen rightly releases Input grab, which destroys the locked pointer. Fix: `keys wait:5000`
   holds a keyboard on the seat while the pointer runs, as a real desk always has one.
c. Why wlrctl failed in T75 (likely; not checked): it makes and drops a pointer per call, so the seat gains its pointer
   only as the motion is sent.

## Result

28 pass lines, exit 0 (runs 4 and 5 of the day; the first three failed as above). The groups:

- hint, and the stats Key combo;
- Wayland keys and shortcuts;
- mouse: moves sum to 40, -30 (as sent); button down and up; scroll -240;
- X11 keys and shortcuts: A, Super, T with Super held, Tab with Alt held and Esc reached the Host, sway's Super+T,
  Alt+Tab and Super+Esc did not fire, and lumen logged no grab failure.

The X11 screenshot shows the Host's desktop in lumen's window. `stream-x11.log` names winit's x11 backend, and the
script now checks that (a pass line).

## Review fixes

The spec review found the docs claimed more than the script checked: the mouse check now asserts the exact sums
(40, -30; a virtual pointer has no acceleration) instead of their signs, and the X11 run checks that lumen's log
names winit's x11 backend. The keyboard held on the seat during the pointer steps now stays 10 s, not 5 s, so a slow
pointer cannot outlast it. The warp to 960,540 lands on lumen's window because sway tiles the one window over the
whole screen (`wl_pointer.enter` at 960,540 on lumen's surface in the WAYLAND_DEBUG run).

## Not verified

- The person's own Hyprland: the check runs in sway.
- A real X session: Xvfb is not installed, so only Xwayland ran.
- The mouse under X11: not part of the task.
- Which mechanism kept sway's shortcuts off under X11 (Xwayland passing the X grab on to sway is a guess; not traced).
- The Windows and Mac groups: other tasks.
