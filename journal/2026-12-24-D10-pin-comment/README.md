# D10: pin.sh header comment after T120

## What was done

- `scripts/apollo-host/pin.sh` header: now says that since T120 `audio_tone_live` and `clipboard_live` wait up to
  10 s for the grant after a fresh Pairing and retry the launch, so the first run launches.
- `docs/test-host.md` had the same stale sentence ("run it again with the same Pairing folder"); fixed the same way.
- Live re-run of `clipboard_live` (what T120 skipped), on the Apollo test host with a fresh Pairing folder:
  "clipboard_live: OK" (launch, set/get, video and audio kept decoding). `down.sh` ran afterwards.

## What failed along the way

- Two earlier runs failed at Pairing ("connection closed", then "the PIN was probably wrong") although `pin.sh`
  printed "PIN accepted". This is the stale pending request flake T120 already recorded. The third run, started
  after a pause with `pin.sh` delayed 2 s, passed.

## Not verified

- Whether the retry actually fired in this pass: the grant likely landed first, so only the pass itself is shown
  (T120 forced the race with a delayed grant).
