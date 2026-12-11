# T15: pair lumen-crypto with a live Host

Date: 2026-12-11. This runs the check that F1 skipped: pair lumen-crypto (the Client identity and Pairing crypto) with a real Sunshine or Apollo Host.

## What changed

- `crates/lumen-crypto/examples/pair_live.rs` (new): a Live check run by hand, not part of the test gate.
  - Usage: `cargo run -p lumen-crypto --example pair_live -- <host:http-port> <pin> <devicename> <identity-dir>`
  - Walks Pairing steps 1-4 over plain HTTP with std `TcpStream` and lumen-crypto's `ClientPairing`, and saves the identity in identity-dir.
  - Prints only step names and the outcome. Never the PIN, keys or certificates.
  - Step 5 (HTTPS pairchallenge) needs a TLS client, which is lumen-proto's job (F2). Instead the result is checked with an HTTPS `/serverinfo` request using the saved certificate.

## Verification

- Against the Test host (`scripts/test-host/up.sh`, Sunshine 2026.1210 nightly in Docker, HTTP port 57989), with `scripts/test-host/pin.sh` entering the PIN: all four steps passed, "paired" printed, exit 0.
- curl over HTTPS (port 57984) with the saved client cert and key: `/serverinfo` showed PairStatus 1, and `/applist` listed Desktop.
- Wrong PIN (client PIN 1111, PIN 2222 entered on the Host): the client stopped at step 3 with "the Host's answer does not match: the PIN was probably wrong", exit 1. pin.sh's own curl timed out (exit 28) on this run, but the Host had taken the PIN, since the client got past step 1.
- Test host torn down with `scripts/test-host/down.sh`. Its state dir is git-ignored and keeps the paired test clients.

Result: F1's crypto (AES key from salt and PIN, challenge hashes, certificate signature bytes, RSA SHA-256 signing and verification) works with a real Sunshine.

## Not verified

- Apollo: no Apollo Host on this machine, and the Test host is Sunshine only. Apollo uses the same four steps per docs/protocol.md.
- Step 5 from lumen code: waits for lumen-proto's TLS client (F2). Covered here by curl with the saved cert.
- The person's own Hosts over Tailscale: not used, as the rules forbid real Hosts in checks run by agents without a person.
