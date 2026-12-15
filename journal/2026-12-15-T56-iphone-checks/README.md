# T56: run the iPhone group of docs/checks.md on the iPhone 15 Pro rig

## 2026-12-15, first try

- `scripts/iphone-tool.sh` exited 69: "the iPhone 15 (00008130-0018450C3661001C) isn't on USB, or isn't trusted".
- `lsusb` lists no Apple device, and `ios list` cannot reach usbmuxd. So the phone is not plugged in.
- Nothing run on the phone yet. Parked with `agent-runner wait-for iphone15`; the task goes on once the phone is back.

## Not verified

- Every line of the iPhone group in docs/checks.md: the phone is not on this desktop's USB.
