# T189: the next display Key combo goes round three displays of the Foundation test host (2026-12-29)

Outcome: passed live. The check B132a skipped (three displays on a Foundation-Sunshine Host) now runs and passes: the pictures went 1 -> 3 -> 2 -> 1, the Host's order.

## What was run

- `FOUNDATION_HOST_DISPLAYS=3 scripts/apollo-host/foundation.sh up` on the T490. The VM's existing disk took the third display, so there was no reinstall.
- `scripts/apollo-host/foundation.sh check`, with the count at 3.

## Result

- `/displays` listed DISPLAY1 (primary), DISPLAY3, DISPLAY2, none virtual.
- lumen logged count=3 before the Stream.
- The pictures went 1 -> 3 -> 2 -> 1. That is the Host's order, not number order.
- During the Stream each `/displays` list lacked the streamed display (3,2 then 1,2 then 1,3).
- The check printed its pass line for all three displays and back to the first.

![start, press 1, press 2 and press 3, left to right](round.png)

## Changes to the test host

- `scripts/apollo-host/foundation.sh`: `FOUNDATION_HOST_DISPLAYS` sets 2 (the default) or 3 displays at `up`. Each display beyond the first is another virtio GPU. The count is kept in `host.env`, and `check` reads it from there. Changing it needs `down` first.
- `up` on an installed VM also updates `marks.ps1` over the VM's ssh and restarts it through the scheduled task `lumen-marks`.
- `check` presses the next display Key combo once per display. The expected order comes from `/displays`, starting at the primary display. It passes only if the pictures go round in that order and back to the first.
- `scripts/apollo-host/foundation/marks.ps1`: display 3 is green (display 1 blue, display 2 orange).
- Docs: `docs/test-host.md`, `docs/checks.md` and the `GLOSSARY.md` entry for the Foundation test host now say two or three displays.

## Tried and failed

My first script edit failed on a nested heredoc delimiter and changed nothing.

The spec review found that `up` could report success when the marks.ps1 update failed inside the VM. PowerShell reading
from stdin goes on after an error, so the steps are now one block and `up` wants its last line.

## Two-display rerun

After `down`, `up` with the default two displays and `check` passed too: pictures 1 -> 2 -> 1.

## State left

The VM is stopped, its disk kept on the T490 with the new marks.ps1 in it. Docker and the sleep inhibitor on the T490
are stopped, as before the task.

## Not verified

- Physical monitors on a real GPU. The VM's three displays are the displays of virtual GPUs. Windows and Foundation treat them as real, not as Foundation's virtual display. Foundation-Sunshine
  ships for Windows only. Of the machines in agent-runner hosts, the ssh config and the tailnet, the only Windows PC is
  the work laptop, which was offline; the others run Linux, macOS, iOS or Android. So this needs a person with such a PC.
- More than three displays.
- A first `up` from a purged state with the changed scripts: it would reinstall Windows. Only the VM installed by T79 was
  started.
