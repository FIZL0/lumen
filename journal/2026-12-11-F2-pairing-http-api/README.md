# F2: lumen-proto pairing and Host HTTP API (2026-12-11)

Date: 2026-12-11. Files in `crates/lumen-proto`. Builds on F1 (`crates/lumen-crypto`, the pairing crypto).

lumen-proto now speaks to the Host over HTTP and HTTPS: the serverinfo, the Pairing, and the calls a
Stream needs before RTSP (applist, launch, resume, cancel). `pair()` runs the whole Pairing with
lumen-crypto's `ClientPairing` and then proves the pinned HTTPS channel with `pairchallenge`.

## What changed

- `src/http.rs`: `HostClient`. Plain HTTP first; `pinned()` gives an HTTPS client with the Client
  certificate, which accepts only the Host certificate received at Pairing. The pin is a custom rustls
  `ServerCertVerifier` that compares the DER bytes and checks the handshake signatures with the
  certificate's key. Calls: `server_info` (HTTPS when pinned, else HTTP), `server_info_http`,
  `app_list`, `launch`, `resume`, `cancel`. The XML is parsed with roxmltree:
  - `ServerInfo`: the Sunshine fields, plus Apollo's `Permission`, `VirtualDisplayCapable` and
    `DriverReady`, the `ServerCommand` list and `currentgameuuid`. `kind()` tells Sunshine from Apollo.
  - App list: Apollo's UUID and IDX, and the "Permission Denied" placeholder, id 114514.
  - Launch and resume replies: `sessionUrl0`.

  A root `status_code` other than 200 becomes `HostError::Status`. `LaunchRequest` sends the gamepad
  and HDR fields as neutral 0s and `corever=1`. Errors never carry URLs (reqwest's `without_url`),
  because `/launch` and `/resume` carry the Stream key (rikey). The UniqueId is 16 random hex
  characters. Timeouts: 5 s for ordinary requests, 20 s for launch and resume, none for pairing step 1.
- `src/pair.rs`: `pair()`. It calls serverinfo and refuses a Host whose app version major is below 7,
  runs the four HTTP `/pair` steps with `ClientPairing`, then step 5 (`pairchallenge`) over pinned
  HTTPS. It returns `Paired { host_cert_der, server_info, client (pinned) }`.
  On any failure after step 1 it sends the Pairing cancel request (`cancel_pairing`). If the future is
  dropped (the person gave up while the PIN was pending), a drop guard spawns the Pairing cancel
  request on the tokio runtime. A 409 at step 1 (a stale pending Pairing of ours) gets a cancel request
  and one retry.
- The Pairing cancel request is `GET /pair?uniqueid=..&devicename=..&updateState=1&clientpairingsecret=00`.
  It is a step that always fails, because the secret is too short. Both Sunshine and Apollo drop the
  pending Pairing when a step fails (`ref/sunshine/src/nvhttp.cpp` `fail_pair` and the erase of failed
  sessions in `pair()`; `ref/apollo/src/nvhttp.cpp` `fail_pair` through `remove_session`). Neither has
  an `/unpair` route. Apollo answers an unknown `phrase` with 404 and keeps the session, and Sunshine
  has no `/unpair`, so Moonlight's `/unpair` would do nothing on either Host.
- `tests/pair_mock.rs`: 7 tests against an in-test mock Host (hyper and tokio-rustls, mutual TLS). The
  mock does the Host side with lumen-crypto:
  - a full Pairing, then serverinfo, applist, launch, resume and cancel over pinned HTTPS;
  - a wrong PIN ends with the Pairing cancel request (the Client's secret is never sent), and the same
    uniqueid can retry at once;
  - a stale pending Pairing gives a cancel request and a retry;
  - giving up while waiting for the PIN sends the Pairing cancel request;
  - a Host older than Gen 7 is refused before `/pair`;
  - an invalid PIN sends nothing;
  - HTTPS accepts only the pinned Host certificate: a wrong pin is a TLS failure, an unpaired Client
    gets 401, and no pinning gives `NotPinned`.

  The keys are RSA 2048, because ring's TLS needs at least 2048 bits. They are generated once per run,
  in two threads. The test takes 4-9 s in debug.
- `src/http.rs` unit tests: 13, XML parsing from `tests/fixtures/`. The `sunshine-*.xml` files were
  recorded from the virtual test host (Sunshine 2026.1210). The `apollo-*.xml` files are synthetic,
  shaped from `ref/apollo/src/nvhttp.cpp`.
- `examples/pair_live.rs`: a live check that a person runs against the test host only. It does an
  optional wrong PIN first, then the right PIN, then HTTPS serverinfo and applist.
- `GLOSSARY.md`: added "Pairing cancel request".

## Decisions

- reqwest 0.12 with the feature `rustls-tls-manual-roots-no-provider`, not 0.13. The 0.13 rustls
  features pull in rustls-platform-verifier, which lumen would never use.
- No crypto backend in lumen-proto. It uses rustls's process-wide default provider
  (`CryptoProvider::get_default`), which the application installs. `HostClient::new` returns
  `HostError::Tls` if none is installed. Reason: ring and aws-lc-rs compile C, and the iOS cross-check
  in `scripts/check-targets.sh` cannot build C for iOS on this Linux machine (cc-rs needs `xcrun` and
  the Apple SDK: `TargetConditionals.h` not found). rustls advises libraries not to choose a provider.
  Tests and examples install ring (a dev-dependency). A follow-up is filed for lumen-app to install a
  provider.
- TLS session resumption is off. Sunshine 2026.1210 ends a resumed TLS 1.3 handshake with an
  InternalError alert. The live check found it: pairchallenge worked, but the next HTTPS serverinfo on
  the same reqwest client failed.
- Cancel on 409, then retry once. Sunshine's 409 is exactly the stale-session problem this task has to
  handle.

## Live check

Virtual test host (Sunshine 2026.1210 in Docker, 127.0.0.1:57989):

- Wrong PIN (Client used 1111, Host was given 2222): wrong-PIN error and the Pairing cancel request was
  sent. `pin.sh` got `status false` straight away: the Host completed the session as failed instead of
  waiting.
- Right PIN with the same uniqueid: paired (no 409). HTTPS serverinfo gave PairStatus 1, and applist
  gave `[Desktop]`.
- A one-off run also did launch (`rtspenc://172.17.0.3:58010`; the Host was busy, running app Desktop),
  resume, and cancel (the Host was free again).

The test host was stopped afterwards, and the scratch identities were deleted.

## Tests

- `cargo test -p lumen-proto`: 13 unit and 7 integration tests pass.
- `cargo clippy -p lumen-proto --all-targets`: clean.
- `scripts/check-targets.sh` (host, aarch64-apple-ios, aarch64-linux-android): passes.

## Second session (closing F2)

The first session's code (17c32e5) reached main, but its session ended before `done`. The journal and
the docs/protocol.md note stayed uncommitted, and the runner saved them on `leftover/F2`. This session
took both files from there unchanged, apart from this section. The F21 follow-up (lumen-app installs
the rustls provider) was already filed. Since then T21 has paired lumen on main with a live Apollo 0.4.6
Host (B2 fixed the closed-connection problem): a wrong PIN was refused, the right PIN paired, and the
HTTPS applist worked. The gate was run again on main as it is now.

Spec review (on the F2 code diff, as it is on main): nothing is missing. It raised two points, and
neither got a change:
- If step 5 (`pairchallenge`) fails after step 4 succeeded, the Host has already stored the Client
  certificate, and the Pairing cancel request cannot remove it. No fix is possible from the Client:
  neither Sunshine nor Apollo has an HTTP unpair route (`unpair_client` is only reached from their web
  UI). A pending session is not left behind, so a retry is not refused.
- The drop guard sends no cancel request when the future is dropped with no tokio runtime running.
  lumen runs only on tokio, and when the runtime has shut down the process is ending anyway.

The review also listed work the brief did not ask for: the live example, the XML fixtures, the
Gen-7 refusal, the retry on 409 and the drop guard. All of it is already on main and supports the
brief's checks, so it stays.

## Not verified

- Apollo parsing of every field is tested only with synthetic replies. Apollo's Pairing cancel
  behaviour is read from source; T21 later saw a wrong PIN refused on Apollo 0.4.6, followed by a
  successful retry.
- Windows, macOS, iOS and Android at runtime: only compiled (iOS and Android through check-targets).
  ring is not part of those builds.
- Apollo OTP pairing (`otpauth`): not part of this task.
