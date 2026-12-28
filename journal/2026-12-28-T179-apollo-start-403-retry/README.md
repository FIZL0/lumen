# T179: start apollo retries a 403 for up to 20 s

## What and why

- `start apollo` sometimes failed with "pairing or the first Stream failed" (seen in B119): two live checks both got 403 within 50 ms.
- `pin.sh` already ran in the foreground, so it had ended before the second live check. The missing part was the retry.
- Now: `scripts/app-user.sh`, `pair_apollo` and the new `refused_403` (reads the last line of `pair.log`). While the answer is 403, the live check runs again, already paired, 1 s apart, for up to 20 s. Then start fails and names `pair.log` and `apollo-pin.log`.
- A first failure that is not a 403 is no longer retried. Before, any failure got one retry.

## Checks

- `bash -n` passes.
- Real Apollo test host: `start apollo` then `stop`, 5 times in a row. All starts exit 0; all stops exit 0 and unpaired. Run 1 got one 403 and passed on the first retry; runs 2 to 5 passed with no 403.
- Limit: with the grant in `pin.sh` switched off for one run (restored after), 19 retries, then start failed after 20 s with the new message, and the Client was unpaired. VM stopped with `down.sh` afterwards.

## Not verified

- A start that needs more than one retry and then succeeds was not seen.
- Why Apollo still answers 403 just after the grant was not looked into.
- shellcheck: not installed here, so not run.
