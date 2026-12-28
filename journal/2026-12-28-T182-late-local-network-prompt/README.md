# T182 late Local Network prompt

## Problem

`scripts/iphone-check.sh` accepted iOS's Local Network prompt once, 3 s after lumen launched. On 2026-12-28 (R65a)
the prompt came later. It covered My computers and took the tap, so the Host's Connect did not start a Stream. The
check failed with "Connect did not start a Stream", though Pairing had worked.

## Change

- New helper `local_network_accept` in `scripts/iphone-check.sh`. It asks WebDriverAgent for the alert's text and
  accepts only when the text names the local network. Any other alert stays up for the screenshots.
- The phone step now looks for the Host's row in a loop (up to 10 looks). After each look it calls
  `local_network_accept`; if a prompt was up, it accepts it and looks again. The tap comes only right after a look
  with no prompt.
- The first try 3 s after launch is unchanged.
- `docs/iphone.md`, the `phone` step: says the late prompt is accepted again before the tap that connects.

## Checked

- `bash -n scripts/iphone-check.sh` passes.
- 2026-12-28 11:26: `TEST_HOST_BIND=<LAN address> scripts/iphone-check.sh all` passed on a fresh install on the iPhone 15 Pro (69 pointer moves, 2 button events, the typed text came back whole). This run was made with the first version (accept before and after `wait_word`). The prompt was not late in that run: `local_network_accept` accepted nothing in it.
- Last full run, `TEST_HOST_BIND=<LAN address> scripts/iphone-check.sh all`, with the loop: PASS, exit 0 (66 pointer moves, 2 button events, text "lumen-iphone-112935" came back whole). The log at `target/iphone-check/t182.log` does not record the command or the script version. Its text does not contain "accepting the Local Network prompt", so no prompt was accepted in that run.
- So the helper was tried on its own afterwards: fresh install, launch, the early accept left out. The prompt was up 2 s after launch ("Allow "lumen" to find devices on local networks?"); `local_network_accept` accepted it (returned 0), and a second call found none (returned 1).

## Review

The spec review found that a prompt coming up while the script looked for the row would have hidden the row until
`wait_word` gave up. The loop fixes that: each look is followed by an accept, and a prompt that is up gets accepted
before the next look. A failed accept is not reported (`alert_accept` ignores its error), so the next look tries again
while the prompt is still up, within the 10 looks. The gap that remains is the screenshot: it is taken before the
last accept check, so a prompt that comes up between the last accept and the tap is not seen, and the tap lands on it.

## Tried and failed

- 2026-12-28 11:17: `scripts/iphone-check.sh all` ran on the iPhone 15 Pro. The Mac answered this time and built the app; it was signed and installed fresh. It stopped at Pairing with "the test host refused the PIN" ("No pairing request is waiting after 30s"): the phone's Tailscale was off (`tailscale status`: offline, last seen 3h ago) and the script's default address is this desktop's Tailscale address, so the request never reached the Test host. Not caused by this change, which comes later in the script and was not reached.
- When the run ended it gave the phone back, and another project's session took it.

## Not verified

- A prompt that comes late by itself inside a full run. It cannot be made to come late on demand, so the helper was tried on its own instead. The loop has not met a real prompt inside a full run either; only the helper has met one.
- The default Tailscale address (the phone's Tailscale was off).
