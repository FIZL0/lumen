# T50: agent-runner status lists iphone15 as free

## What I did

- `agent-runner status` (13:33): T45's tool is merged, and the runner already runs its check from the main checkout:
  "Tools: … iPhone 15 Pro: the iPhone 15 (00008130-0018450C3661001C) isn't on USB, or isn't trusted". So the
  tool appears in status with its label, and the missing path works there.
- `scripts/iphone-tool.sh` by hand: exit 69, the same line.
- `ios list`: `dial unix /var/run/usbmuxd: connect: connection refused`; `lsusb` shows no Apple device. The
  phone is not plugged in (or usbmuxd is down because nothing is attached).

The free path needs the phone attached, so the task waits for the tool: `agent-runner wait-for iphone15`.

## Not verified

- status listing iphone15 as **free**: the phone is not on this desktop's USB at 13:33; waiting on the tool.
