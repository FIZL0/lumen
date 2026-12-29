# T79: the Foundation test host on the T490, two displays (2026-12-28)

Outcome: the Foundation test host works and installs unattended. The display list passes: `/displays` lists two
displays, neither virtual. The next display Key combo fails on a lumen bug, filed as B132. Its trial fix passed the
check both ways (1 -> 2 -> 1), but the trial patch is not in the branch.

## What was done

- `scripts/apollo-host/foundation.sh` with `up`, `pin`, `displays`, `check` and `down`. Its installer files are in
  `scripts/apollo-host/foundation/` (install.bat, install.ps1, marks.ps1).
- `foundation.sh check` runs lumen's window in a headless sway. It pairs a fresh Client, asks `/displays`, then
  streams and presses the next display Key combo twice, saving three pictures.
- Docs: docs/test-host.md ("Foundation test host on the T490"), docs/checks.md (the two-display group and item 9),
  docs/SETUP.md ("The T490: Foundation test host (T79)"), docs/protocol.md section 9.7, and GLOSSARY.md
  ("Foundation test host").
- Filed B132 with `agent-runner plan add`.

## What failed on the way

- A tailnet publish was blocked. The T490's firewall (ufw-docker) lets LAN addresses reach containers, not tailnet
  ones. The ports are published on the T490's LAN address instead, and the firewall was not changed.
- The installer ignored its component list under /VERYSILENT and installed the virtual display driver. Windows then
  waited for ever at an "install this device software?" prompt. install.ps1 now runs the installer's worker mode
  with `--components`.
- Display 2 was off, and named 3, until a restart. install.ps1 now ends with a restart, and Foundation starts after it.
- The check first gave a false pass. "The picture differs" was also true for lumen's Host list after a Stream that
  ended. So `shown()` in foundation.sh now requires display 2's colour (orange) before it calls a picture a switch.
- Mode changes the VM refused left the displays half painted. resolution_change and refresh_rate_change are now
  `no_operation`.

## Decisions

- Windows Server 2025, as on the Apollo test host.
- The LAN address, not the tailnet, because the firewall stays as it is. Each `up` makes the container anew, so a
  new LAN address on a later day is fine.
- A VM of its own, without Apollo: Foundation-Sunshine is a Host of its own, and the Apollo test host here has one
  display.

## Files in this folder

- `displays.json`: `/displays` from the paired Client, with both displays listed and neither virtual.
- `displays-during-stream.json`: `/displays` during the Stream. Only display 2 is listed, because display 1 is left
  out while it is streamed (the first cause in B132).
- `main-before-after-again.png`: lumen as on main, three pictures (before, after the Key combo, and after a second
  one). It stays on display 1 each time, so the switch never happens.
- `trial-fix-before-after-again.png`: the same with the trial patch. It goes display 1, display 2, display 1.
- `trial-fix.patch`: the trial patch, not in the branch. In crates/lumen-app, `next_display` in session.rs picks the
  first listed display when the current one is missing, and `switch_display` in shell/stream.rs calls
  `session.stop(false)` instead of `stop(true)`.

## State left

- The VM is stopped. Its disk is kept on the T490, and `down` removed the container. The next `up` is quick.
- Docker was stopped before the work, and it is stopped again.
- The desktop's state folder (`~/.local/share/lumen-foundation-host`, mode 700) is kept.

## Also found

- Foundation-Sunshine honours `display_name` on `/resume` (its log: "Launch session will use specified display"). This
  answers an open question in the F25 journal: `customScreenMode` is not needed.
- With three displays, the trial's "first listed" would swing between two of them and never reach the third. The real
  fix should remember the full display list, for example asked before the Stream starts, and keep the current
  display's place.

## Not verified

- A real Host with two physical monitors and a GPU.
- Three displays.
- Sound: the VM has no sound device.
- Whether Foundation leaves out the streamed display with its other capture method, WGC. WGC is not available when
  Foundation runs as a service, so this run used DXGI desktop duplication.

## After the spec review

Fixed: `down --purge` left the image when Docker was stopped; `check` now also requires `vdd.state` to be
`driver_missing`, since Foundation sends no `is_virtual`; `up` refuses a port other than the installed one. Then a
purge with Docker stopped (no image or folder left) and a third unattended install, with lumen as on main: the display
list passed and the Key combo step failed on B132, as before.
