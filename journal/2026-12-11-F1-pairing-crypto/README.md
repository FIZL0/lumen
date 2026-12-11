# F1: lumen-crypto client identity and pairing crypto in pure Rust

Date: 2026-12-11. Pure Rust, no OpenSSL. Files in `crates/lumen-crypto`.

The Client makes its own identity: an RSA 2048 key and a self-signed X.509 certificate. Pairing
with a Host is the one-time PIN step, and the crypto for it is written here as a `ClientPairing`
walk through steps 1-4 of `docs/protocol.md` 2.2. No network code is in this crate; lumen-proto
wires it to the Host.

## What changed

- `src/identity.rs`: `ClientIdentity`. Generates an RSA 2048 key (rsa 0.9) and a self-signed
  certificate (x509-cert 0.2 builder): SHA-256 with RSA, CN "NVIDIA GameStream Client", 20-year
  validity (7305 days), random positive serial, v3 with no extensions like Moonlight's
  (`Profile::Manual`; the builder writes v1 when there are no extensions, so the TBS is set to v3
  and signed again). PEM and DER export. The key file is written 0600 on Unix through
  `src/private_file.rs` (the one platform `cfg` in the crate, in its own module), key first and
  certificate last via temp-file renames; a key with no certificate is replaced. `from_pem` checks that
  the certificate matches the key. `save`, `load` and `load_or_generate` work in a caller-given
  directory, as `client-cert.pem` and `client-key.pem`. A stored identity that fails to parse is
  an error and is never silently replaced, because replacing it would unpair every Host. `Debug`
  prints `[redacted]`.
- `src/pairing.rs`: SHA-256 hash; `derive_aes_key` (H(salt || pin)[..16]); `AesKey` (AES-128-ECB,
  zero padding, zeroized on drop, redacted `Debug`); `challenge_hash`; RSA PKCS#1 v1.5 SHA-256
  sign and verify; `cert_signature` (the outer signature value); `cert_public_key`; and
  `ClientPairing`. Its errors are `WrongPin`, `HostSignatureInvalid` (a man in the middle),
  `AlreadyPairing` (empty plaincert), `OutOfOrder`, `InvalidPin` and `Malformed`.
- `tests/pairing_crypto.rs`: 12 tests. A test Host is built inside the test, mirroring the
  nvhttp steps of Sunshine. Covered: a full exchange that pairs, a wrong PIN that is detected,
  and an impostor certificate that is detected. Known-answer vectors cover SHA-256 ("abc"), the
  salt-and-PIN AES key, AES-128-ECB (FIPS-197 C.1 and derived-key vectors with zero padding) and
  the challenge hash. The vectors were computed independently with Python hashlib and the
  `openssl enc` CLI. OpenSSL was used only to compute them and is not a dependency.

## Decisions

- Pure RustCrypto (rsa and x509-cert) instead of rcgen. rcgen needs ring or aws-lc-rs and cannot
  generate RSA keys itself.
- SHA-256 only, for Gen 7 and newer Hosts, per `docs/protocol.md` section 12.
- Hex encoding of the wire values is left to lumen-proto.
- Most tests use 1024-bit keys to keep debug builds fast. One test generates and stores a real
  2048-bit identity. The test run takes about 4 s.

## Tests

- `cargo test -p lumen-crypto`: the 13 tests in `tests/pairing_crypto.rs` pass, with the
  run at about 4 s. They also check the self-signature, v3 with no extensions, and the 0600 key
  file mode.
- By hand, once: a generated 2048-bit identity read by the `openssl` CLI: `x509 -text` shows
  Version 3, sha256WithRSAEncryption, CN=NVIDIA GameStream Client, 20 years; `openssl verify`
  says OK; the certificate's and the key file's public keys match. The key was deleted after.

## Spec review

Findings fixed: key file permissions, CA extensions (`Profile::Root`) replaced by none, an
untested self-signature claim now tested, leap days in the validity, a save cut off half way.

## Not verified

- Pairing against a real Sunshine or Apollo Host. No live Host is used in the tests. This needs
  the test Host or a live check, which lands with the pairing code in lumen-proto.
- The Windows arm of `private_file.rs` passes `cargo check --target x86_64-pc-windows-gnu`; it was
  not run on Windows (no Windows machine here).

## Known risk

- rsa 0.9 has the Marvin timing advisory (RUSTSEC-2023-0071) on private-key operations. Lumen
  signs only locally with its own key, so exposure is low. A follow-up is to move to rsa 0.10
  once x509-cert follows.
