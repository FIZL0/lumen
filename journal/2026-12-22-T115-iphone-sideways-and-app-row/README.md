# T115: sideways Edge menu and End confirm popup, and Host details' App row, on the iPhone 15 Pro (2026-12-22)

Result: both checks passed on the real phone. T114 moved them here from the runner's Try these by hand list.

## What was done

1. `IPHONE_ME=T115 KEEP_HOST=1 TEST_HOST_BIND=<desktop LAN address> scripts/iphone-check.sh all` passed: a fresh
   install, Pairing, a 10 s Stream, trackpad input and typing. The LAN address was used because the rig's phone is
   not on the tailnet (see T78). The Mac did not answer, so the app was built on Linux.
2. The phone's lock was taken by hand (`ui-15.sh lock T115`), and `scripts/iphone-check.sh` was sourced for its
   helpers. lumen was launched.
3. A second app, "Big Clock" (a detached 900x900 xclock), was added to this worktree's git-ignored Test host state
   (`scripts/test-host/state/home/.config/sunshine/apps.json`), as F77 did, and the Test host was restarted. Without
   it the App choice would have only one entry. The file was put back to Desktop only at the end.
4. App row: the Host's ⋯ opened Host details. The App row was screenshotted, its drop-down opened, Big Clock picked,
   and Connect tapped.
5. Sideways: during that Stream the phone was turned with WebDriverAgent's orientation call (`POST
   /session/<id>/orientation {"orientation":"LANDSCAPE"}`; WebDriverAgent then reported 852x393 points). A swipe in
   from the left edge (a WebDriverAgent touch action from x=1 to x=250 points) opened the Edge menu. End Stream showed
   the popup; Cancel was tapped, the menu opened again, End Stream, then End.
6. The phone was turned back upright (`PORTRAIT`), its lock released (`ui-15.sh unlock T115`, which closes apps and
   locks the screen), and the Test host stopped.

## Results

### F77: the App row on a phone (passed)

- [f77-app-row-iphone.jpg](f77-app-row-iphone.jpg): Host details of the paired Test host. The App row sits under
  Virtual display and reads `Desktop (default)` with a drop-down arrow, in the same style as the Virtual display row.
  Nothing is cut off or covered.
- [f77-app-choice-list-iphone.jpg](f77-app-choice-list-iphone.jpg): the drop-down lists `Desktop (default)` (picked)
  and `Big Clock`. The Host's own Desktop entry is not listed twice. The drop-down's words are in egui's own small
  font, not the kit's, as the Virtual display drop-down is; this matches the Linux app (`app-list.png` in the F77
  journal).
- [f77-app-big-clock-chosen-iphone.jpg](f77-app-big-clock-chosen-iphone.jpg): after the pick the row reads
  `Big Clock`.
- [f77-stream-big-clock-iphone.jpg](f77-stream-big-clock-iphone.jpg): Connect streamed the big clock. The Test host's
  log shows `/launch` with appid 703370601 (Big Clock's, not Desktop's 881448767) and `Spawning [xclock -geometry
  900x900+500+90 -update 1]`.

### F73 and F76 sideways (passed)

- [f76-edge-menu-sideways-iphone.jpg](f76-edge-menu-sideways-iphone.jpg): the sideways Edge menu shows "lumen", End
  Stream (red, power icon), Next display (monitor), Stats (chart), Paste as typing (clipboard), Ctrl+Alt+Del (lock)
  and Cancel. That is the same set and order as the renderer's
  `journal/2026-12-22-F76-edge-menu-icons/edge-menu-icons-sideways-light.png`: Portrait and Fit picture are left out
  sideways there too. Each icon is at the left of its words, and no words are covered. The panel starts right of the
  Dynamic Island's side, inside the Safe area. The panel is dark (the phone is in dark mode); the renderer's picture
  is the light one. Cancel overlaps the top of the Keyboard toolbar, which stays under the menu.
- [f73-end-confirm-sideways-iphone.jpg](f73-end-confirm-sideways-iphone.jpg): "End the Stream?", the line "The Host
  closes the app you are using.", a red End on the left and Cancel on the right, centred over the dimmed picture. The
  layout matches the renderer's `journal/2026-12-22-F73-end-confirm/end-confirm-sideways-black.png`. The clock's
  second hand moved between the menu and popup screenshots, so the Stream kept running.
- [f73-cancel-then-end-sideways-iphone.jpg](f73-cancel-then-end-sideways-iphone.jpg), left to right: after Cancel
  (the Stream goes on), the popup opened again, after End (the Host list, sideways).

## What failed along the way

- `ui-15.sh unlock` called without the task id fails (`$2: unbound variable`); it takes `unlock T115`.

## Not verified

- The App row against an Apollo Host: that is on T59 (the Apollo test host), not here.
- Turning by a real hand: the turn went through WebDriverAgent's orientation call, as in T98.
- The sideways Edge menu with a Host key combo: a fresh install has none, and T110 checked that row upright.
