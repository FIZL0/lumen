# T15: pair lumen-crypto with a real Sunshine host (2026-12-11)

Task T15 ran the check that F1 skipped: pair the Client with a real Sunshine or Apollo Host. The
target was lumen's test host (`scripts/test-host/up.sh`, the Docker Sunshine 2026.1210 nightly on
127.0.0.1:57989), never a person's own Host.

## What changed

- `crates/lumen-crypto/examples/pair_live.rs`: a live check, not a test. It uses only std, plain
  HTTP over `TcpStream`, and walks pairing steps 1-4 with lumen-crypto's `ClientPairing` against
  the Host. It stores the Client identity in a directory the caller gives, kept outside the repo.
  It never prints the PIN, keys or certificates.
  Usage, while the test host is up:

  ```text
  cargo run -p lumen-crypto --example pair_live -- 127.0.0.1:57989 <identity-dir> <PIN> &   # step 1 waits for the PIN
  scripts/test-host/pin.sh <PIN> lumen-live-check
  ```

  Step 5 (the HTTPS `pairchallenge`) is lumen-proto's job, task F2.

## Results

- Right PIN: steps 1-4 all answered `status_code=200 paired=1`. The Client verified the Host's
  signature and hash. Then `curl -k --cert client-cert.pem --key client-key.pem
  https://127.0.0.1:57984/serverinfo` showed hostname `lumen-test-host` and `PairStatus` 1.
- Wrong PIN (Client used 1111, Host was given 2222): steps 1-3 answered `paired=1`. The Client
  stopped before step 4 with "the Host's answer does not match: the PIN was probably wrong"
  (`PairingError::WrongPin`). `pin.sh` timed out after 10 s in that run, because Sunshine's PIN
  call waits for the pairing to finish, which the Client had abandoned. That abandoned session is
  what F2's cancel request handles.

## Decisions

- The example lives in lumen-crypto, with T15's files. It uses std only, so there is no new
  dependency and no HTTP stack before F2.
- The uniqueid is random per run.

## Not verified

- Apollo. No Apollo Host is reachable here: the windows-vm container does not publish Apollo's
  ports, and installing Apollo there needs the person's OK (`docs/test-host.md`). Apollo uses the
  same pairing crypto as Sunshine (`ref/apollo/src/nvhttp.cpp`).
- Step 5, the HTTPS `pairchallenge`. Left to F2.
