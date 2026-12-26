# B87a: the live iPhone checks left from B87 (2026-12-25)

Status: in progress.

- 19:45: `scripts/iphone-check.sh all` (IPHONE_ME=B87a, KEEP_HOST=1, over the LAN) passed once, in 2 minutes.
- 19:49: the second run stopped before it touched the phone: "iPhone 15 UI is locked by R150". Each run gives the
  phone back at its end, and another project's task took it while run 2 was building. This is the lock working.
- So `three-runs.sh` in this folder holds the phone across all three runs and the back check.

## Not verified

- Three passes in a row, and the back check: waiting for the phone.
