# T88: Input grab under Xwayland depends on the compositor (2026-12-21)

Done: `scripts/desktop-check.sh` now expects what a compositor without the Xwayland keyboard grab can give, and reads
the protocol list live. It ends with exit 0.

## What was done

- `scripts/desktop-check.sh` starts Xwayland through a small wrapper. The wrapper keeps the list of what sway offers
  in `target/desktop-check/xwayland-globals.txt`.
- If the protocol is offered, the Xwayland Stream expects the same as the Wayland one. If not, it expects sway to act
  on Super+T, Alt+Tab and Super+Esc, and A and Super to reach the Host.
- `docs/checks.md`: a T88 bullet in the desktop group, and a note on the live checklist line that under Xwayland
  Input grab depends on the compositor.

## Decisions

- Read the protocol list live rather than hard-code "sway cannot", so the check becomes strict by itself if sway
  gains the protocol.
- Asked Xwayland itself rather than another client, because a compositor may offer some protocols to Xwayland alone.

## Checked

- Baseline run (before the change, with the fixed vkbd.py): the check failed 6 lines, all in the Xwayland Stream (sway
  acted on the three shortcuts; the Host missed T, Tab and Esc), and nothing else.
- Protocol cause: Xwayland 24.1.15's own protocol log (WAYLAND_DEBUG=client, started by sway through WLR_XWAYLAND)
  lists 58 protocols offered by sway 1.12 (wlroots 0.20.2), and `zwp_xwayland_keyboard_grab_manager_v1` is not among
  them. The Xwayland binary contains the protocol's name; the sway, wlroots and Hyprland binaries do not (looked for
  with `strings`).
- Run after the change: exit 0, 45 pass lines, no FAIL; the kept list has no keyboard-grab protocol.

## Not verified

- The branch where the protocol is offered: no compositor here offers it (sway 1.12 does not), so that branch of the
  check has not run.
- Hyprland was only looked at by its binary; it was not run.
- lumen itself does not notice that it runs under Xwayland (F66).
