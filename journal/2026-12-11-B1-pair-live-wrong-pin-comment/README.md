# B1 pair_live: usage comment pinned the wrong PIN

## What

The usage comment in `crates/lumen-proto/examples/pair_live.rs` told the person to run
`scripts/test-host/pin.sh <wrong-PIN> lumen-live-check` first. That puts the client's own wrong PIN on
the Host, so the PINs match and the wrong-PIN pairing succeeds, and the example exits 1. Found by T19.

## Reproduced

Live on this machine against the virtual test host (`scripts/test-host/up.sh`, Sunshine 7.1.431 in
Docker on 127.0.0.1:57989), on the unchanged code, with PIN 1234 and wrong PIN 9876 (throwaway test
values), following the comment literally:

- `pin.sh 9876` returned `{"status":true}`.
- The example printed "pairing with the wrong PIN ..." then "pairing with the wrong PIN succeeded", exit=1.
- The second `pin.sh` found no waiting request.

## Fix

Comment only, no code change. Both `pin.sh` lines now give the right `<PIN>`. Added a note that the Host
never gets `<wrong-PIN>`, why, and that the first `pin.sh` prints `{"status":false}` and exits 1 as the
expected rejection.

After the fix, with a fresh identity dir and `pin.sh 1234` run twice: the first returned
`{"status":false}`, the second `{"status":true}`. The example printed "wrong PIN detected, pairing cancel
request sent", "paired; Host certificate pinned (726 bytes)", "serverinfo (HTTPS): paired=true", applist
[Desktop], exit=0. Test host taken down afterwards (`down.sh`).

**Not verified**: none.
