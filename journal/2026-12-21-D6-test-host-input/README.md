# D6: input does change the Test host screen (2026-12-21)

## What was wrong

`docs/test-host.md` said input changes nothing on the Test host screen. `scripts/live-check.sh` has the same comment. Both are wrong.

## What was done

- Checked on a headless lumen Stream (`scripts/app-user.sh`). The Host screen was saved with `xwd` before and after each step.
- The container has no `/dev/uinput` and no `/dev/uhid`. Sunshine's libvirtualhid then uses its XTest fallback (libXtst) on display :99. The log still says "initialized linux-uhid-uinput backend", which is misleading.
- XTest acts only on the container's Xvfb. Nothing reaches the person's desktop, so the reason for leaving out `/dev/uinput` still holds.
- Results:
  - Typed text appeared in the xterm.
  - A right click on the desktop opened openbox's menu at the spot clicked.
  - Super+D hid all windows (openbox ToggleShowDesktop). A second Super+D showed them again.
- `docs/test-host.md`: the input round trip paragraph and the first Limits bullet now say this.
- Picture `host-super-d.png` in this folder: left is before, middle is after Super+D with the grab on, right is after a second Super+D.

## What failed first

- Super+D with the Input grab off only typed "d". This is by design: with the grab off, Super stays with the client. Super reaches the Host only while lumen's Input grab is on. The toggle is Ctrl+Alt+Shift+Z.

## Follow-up

- `plan add D` for the wrong comment in `scripts/live-check.sh` (near line 105). It is not changed here.

## Not verified

- Scroll, touch and pen were not checked.
- The iPhone was not used.
