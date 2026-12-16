# T50: agent-runner status lists iphone15 as free

## What I did

- `agent-runner status` (13:33): T45's tool is merged, and the runner already runs its check from the main checkout:
  "Tools: … iPhone 15 Pro: the iPhone 15 (00008130-0018450C3661001C) isn't on USB, or isn't trusted". So the
  tool appears in status with its label, and the missing path works there.
- `scripts/iphone-tool.sh` by hand: exit 69, the same line.
- `ios list`: `dial unix /var/run/usbmuxd: connect: connection refused`; `lsusb` shows no Apple device. The
  phone is not plugged in (or usbmuxd is down because nothing is attached).

The free path needs the phone attached, so the task waited for the tool: `agent-runner wait-for iphone15`.

## 2026-12-16: the phone is back

- The run log (.runner/run.log) at 12:00:19: "iPhone 15 Pro: back, and free", then "T50 goes on: iphone15 is
  free". That is the runner running `scripts/iphone-tool.sh` from the main checkout and reading exit 0.
- `agent-runner status` now: "iPhone 15 Pro: held by T50, 0 min, 2 tasks wait" (B22a, T56 queued behind it), so
  the free → held → waiting flow works too.
- `scripts/iphone-tool.sh` by hand: "free (WebDriverAgent installed, starts on first use)", exit 0.

No change to runner.toml, the script or docs/iphone.md was needed.

## Not verified

none
