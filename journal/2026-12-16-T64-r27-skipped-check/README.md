# T64 — run the check R27 (Watcher W1) skipped

## What was done

T64 was filed automatically as a follow-up to R27, the person-ledger watcher. R27's skipped check was recorded literally as "none", and T64's own Check is "none".

I looked up R27 with `agent-runner plan R27`. It is a watcher that appends to `docs/person-ledger.md` and changes no code. Its last run found nothing new and landed no commit.

So there is no check to run. Nothing was changed in the code.

## Tried and failed

Nothing.

## Not verified

None. There was no check to verify.
