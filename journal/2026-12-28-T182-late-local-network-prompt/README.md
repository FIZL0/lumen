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

## Tried and failed

- 2026-12-28 11:17: `scripts/iphone-check.sh all` ran on the iPhone 15 Pro. The Mac answered this time and built the app; it was signed and installed fresh. It stopped at Pairing with "the test host refused the PIN" ("No pairing request is waiting after 30s"): the phone's Tailscale was off (`tailscale status`: offline, last seen 3h ago) and the script's default address is this desktop's Tailscale address, so the request never reached the Test host. Not caused by this change, which comes later in the script and was not reached.
- When the run ended it gave the phone back, and another project's session took it. Next: the LAN form, `TEST_HOST_BIND=<LAN address>`, once the phone is free.

## State

- No full run on the phone has passed yet. The last run stopped at Pairing, before the late-prompt code.
- The iPhone is held by another project's session since the 11:17 run.
- The Mac (`mba`) answered at 11:17 and built the app.

## Not verified

- A full `scripts/iphone-check.sh` run on the iPhone 15 Pro. It waits for the phone to be free.
- A prompt that really comes late.
