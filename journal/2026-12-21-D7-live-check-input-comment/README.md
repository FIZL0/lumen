# D7: the live-check comment on input (2026-12-21)

## What was wrong

The comment above the input packet count in `scripts/live-check.sh` said input changes nothing on the Test host screen. D6 found that is wrong: input does reach it, through Sunshine's XTest fallback (`docs/test-host.md`, Limits).

## What was done

- `scripts/live-check.sh`: the comment above the `packets=` line now says input still reaches the Test host's Xvfb screen through Sunshine's XTest fallback (`docs/test-host.md`, Limits). It also says this check does not look at the screen; the Host's log shows whether the packets arrived and were decoded.
- Comment only. No behaviour change.

## Checked

- `bash -n scripts/live-check.sh` passed.

## Not verified

- None.
