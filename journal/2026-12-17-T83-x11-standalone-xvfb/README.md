# T83: X11 under a standalone Xvfb in desktop-check (2026-12-17)

Task: run the check T81 skipped, X11 under a standalone X server instead of Xwayland.

## What was done

- Xvfb was not installed, and installing it needs root. Xorg is installed, but only with the modesetting driver (no
  dummy driver), which would take over a real display, so it was not used.
- `pacman -Sp xorg-server-xvfb` gives the package URL without root. The package was unpacked into
  `~/.cache/lumen/xvfb`, and its Xvfb runs with the installed libraries.
- New `scripts/desktop-check/x11input.py` (python-xlib, run through uv): focus, shortcuts, tap, down, up, move, click,
  scroll, shot and report.
- `scripts/desktop-check.sh` gets a fourth part. The Host key and mouse checks are refactored into the functions
  `host_keys` and `mouse_part`, which all runs share.

## What failed first

- First run: lumen exited on Xvfb with "no GPU adapter". Mesa radv says "No DRI3 support detected - required for
  presentation", and wgpu's GL backend reports it is not compatible with the surface. lumen makes its wgpu Instance
  without a display handle.
- Fix: Mesa's lavapipe (package vulkan-swrast, the same Mesa version 26.3.1 as installed), fetched the same way into
  `~/.cache/lumen/lavapipe`. It is given to lumen through VK_DRIVER_FILES and LD_LIBRARY_PATH, for the Xvfb Stream
  only.

## Second run

Everything on Xvfb passed except the exact move sum: 80, -60 instead of 40, -30. Moves and scroll packets each came
twice at the same instant; clicks came once.

- Measured with a lone python-xlib XI2 client on Xvfb: one raw motion event per XTEST move without a pointer grab, two
  with one. The X server sends a grabbing client's raw events through the grab, and again through its root selection.
- lumen uses set_cursor_grab(Confined) on X11 (an XGrabPointer), and winit selects raw motion on the root. So a real X
  session is likely doubled too. Filed as bug B34.
- The doubled scroll comes from XTEST: button 4/5 plus an emulated scroll valuator motion. winit 0.30.13 drops
  XIPointerEmulated buttons but not emulated motion. So the X11 scroll check checks only the direction.

## Results

After the review, the cache folders are named after the package file, so a system upgrade fetches the matching
new version (lavapipe must match the installed Mesa; the script notes a mismatch). A first try kept the colon of
the epoch (`vulkan-swrast-1:26.3.1-3`) in the folder name, which split LD_LIBRARY_PATH and lost lavapipe; the
colon is now replaced with `_`.

Final run (with an empty cache folder, so both packages were downloaded and unpacked by the script): 46 pass
lines and one failure, "Xvfb: the moves add up to 40 right and 30 up, as sent (got 80, -60)", which is B34.
The script exits 1 until B34 is fixed. A screenshot of the Xvfb Stream showed the Test host's desktop in lumen's
window.

## Not verified

- A real X session with a window manager, on real hardware. There is no X session on this machine; the person's
  desktop is Hyprland, and the T490 runs Hyprland too.
- That the doubled moves also happen in a real X session. This is reasoned from the X server's raw event delivery and
  measured only on Xvfb.
- That the scroll double is XTEST-only. This is reasoned from winit's code, not measured with a real wheel.
