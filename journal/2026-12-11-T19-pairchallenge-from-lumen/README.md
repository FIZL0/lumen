# T19: HTTPS pairchallenge from lumen code

Date: 2026-12-11. This runs the check T15 skipped: Pairing step 5 (HTTPS pairchallenge) sent from lumen code, not curl. It needed lumen-proto's TLS client (F2), which is now on this branch's base.

## What changed

No code changed. This entry only records a Live check run.

## Verification

- Ran the existing Live check `crates/lumen-proto/examples/pair_live.rs` (`cargo build --locked -p lumen-proto --example pair_live`) against the Test host (`scripts/test-host/up.sh`, Sunshine 2026.1210 nightly in Docker, HTTP 57989, HTTPS 57984). Fresh identity dir in a scratch folder, random 4-digit PINs.
- Run: `target/debug/examples/pair_live 127.0.0.1 57989 <dir> <PIN> <wrong-PIN>`, with `scripts/test-host/pin.sh <PIN> lumen-live-check` entered twice (once for the wrong PIN, once for the right one).
  - serverinfo over HTTP: Sunshine, https_port 57984.
  - First attempt: "wrong PIN detected, pairing cancel request sent".
  - Second attempt, same Client: "paired; Host certificate pinned (726 bytes)". HTTPS serverinfo showed paired=true, state=SUNSHINE_SERVER_FREE, applist [Desktop]. Exit 0.
- So steps 1-5, the pinned HTTPS client and the cancel request all work against a real Sunshine, driven by lumen's `pair()` in `crates/lumen-proto/src/pair.rs`.

## Found, not fixed

- The first try followed the usage comment in `pair_live.rs` literally: `pin.sh <wrong-PIN>` first. That enters the client's own wrong PIN on the Host, so the PINs match, the "wrong PIN" pairing succeeds, and the example exits 1 with "pairing with the wrong PIN succeeded". The comment is backwards: the Host must get a different PIN (the right one) for the first attempt. Not fixed here, since that file is in lumen-proto and outside T19. Follow-up filed as B1.

## Not verified

- Apollo with step 5 from lumen code. Apollo needs installing in the shared Windows VM plus an ssh tunnel (`docs/test-host.md`). T17 did steps 1-4 there with lumen-crypto.
- The person's own Hosts: not used, per the rules for checks run without a person.

Cleanup: Test host torn down with `scripts/test-host/down.sh`; scratch identity dirs deleted. Its git-ignored state keeps the paired test Clients.
