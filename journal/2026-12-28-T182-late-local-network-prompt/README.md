# T182 late Local Network prompt

## Problem

`scripts/iphone-check.sh` accepted iOS's Local Network prompt once, 3 s after lumen launched. On 2026-12-28 (R65a)
the prompt came later. It covered My computers and took the tap, so the Host's Connect did not start a Stream. The
check failed with "Connect did not start a Stream", though Pairing had worked.

## Change

- New helper `local_network_accept` in `scripts/iphone-check.sh`. It asks WebDriverAgent for the alert's text and
  accepts only when the text names the local network. Any other alert stays up for the screenshots.
- The phone step calls it before it looks for the Host's row in My computers, and again after it finds the row. If it
  accepted one then, it looks for the row again.
- The first try 3 s after launch is unchanged.
- `docs/iphone.md`, the `phone` step: says the late prompt is accepted again before the tap that connects.

## Checked

- `bash -n scripts/iphone-check.sh` passes.

## State

- The iPhone was locked by owl-F33a, another project's session, so there has been no run on the phone yet.
- The Mac (`mba`) did not answer ssh, so the build will be the Linux one.

## Not verified

- A full `scripts/iphone-check.sh` run on the iPhone 15 Pro. It waits for the phone to be free.
- A prompt that really comes late.
