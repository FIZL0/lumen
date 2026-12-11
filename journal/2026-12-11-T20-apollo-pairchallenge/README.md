# T20: HTTPS pairchallenge from lumen code against Apollo

Date: 2026-12-11. This runs the check T19 skipped: Pairing step 5 (HTTPS pairchallenge) sent from lumen code against Apollo, not Sunshine. It is the Apollo half of T19's "Not verified" list.

## What changed

No repo code changed by T20. This entry only records a Live check run. The one-line fix that the run needed was tried as an uncommitted experiment, reverted (lumen-proto is outside T20's files), and filed as bug B2.

## Verification

- Setup: the shared `windows-vm` container was stopped; it was started for the run and stopped again afterwards.
- Apollo 0.4.6 was installed silently (`Apollo-0.4.6.exe /S`) from its GitHub releases.
- This machine already listens on 47984, 47989 and 47990, and lumen's client uses the HTTPS port the Host advertises. So the tunnel could not remap ports as T17 did (58984 and so on). Instead Apollo's base port was moved to 53989 (`port = 53989` in `C:\Program Files\Apollo\config\sunshine.conf`), giving 53984, 53989 and 53990. These were tunnelled 1:1 with `ssh -L` over port 2222.
- The web UI login was set with `sunshine.exe config\sunshine.conf --creds`. The credentials were generated locally, kept in the scratchpad and deleted after the run.
- Result 1 (the finding): `target/debug/examples/pair_live 127.0.0.1 53989 <dir> <PIN> <wrong-PIN>` failed at the very first pairing request: "could not reach the Host: error sending request: client error (SendRequest): connection closed before message completed". It failed immediately.
  - Cause: Apollo closes the connection after answering serverinfo without a `Connection: close` header. reqwest then reuses the dead pooled connection for the next request.
  - Shown with curl doing serverinfo and then pair on one connection: curl printed "Connection died, retrying a fresh connect", and its retry then waited for the PIN as expected.
- Result 2: with the uncommitted one-line experiment (`.pool_max_idle_per_host(0)` in `builder()` in `crates/lumen-proto/src/http.rs`), the same run passed:
  - serverinfo over HTTP: Apollo AppVersion 7.1.431.-1, https_port 53984.
  - Wrong PIN: "wrong PIN detected, pairing cancel request sent".
  - Right PIN: "paired; Host certificate pinned (726 bytes)".
  - HTTPS serverinfo: paired=true, state=SUNSHINE_SERVER_FREE, codecs=0x40001.
  - applist: Desktop, Steam Big Picture, Virtual Display. Exit 0.
  - The PIN was posted through Apollo's web API (`/api/login`, then `/api/pin`, retried each second). It was accepted after 1 s.
- So steps 1-5 of lumen's `pair()` in `crates/lumen-proto/src/pair.rs` work against Apollo once idle connections are not reused. The bug is filed as B2, with its Check: an offline test in `crates/lumen-proto/tests/host_closes_idle.rs`.

## Found, not fixed

- Bug B2: lumen-proto reuses an idle connection that Apollo has already closed, so the first pairing request fails. The fix is `.pool_max_idle_per_host(0)` in `builder()` in `crates/lumen-proto/src/http.rs`. Not applied here, since that file is outside T20.
- Sunshine keeps its connections open, which is why the T19 check on the Test host never showed this.

## Not verified

- lumen's pairing with Apollo as committed on main. It fails until B2 is fixed. Only the patched build passed.
- Apollo's OTP pairing and its per-client permissions.
- The person's own Hosts over Tailscale. They were not used, per the rules for checks run without a person.
- Whether the fix is right for Hosts other than Sunshine and Apollo. It was not tested here; the offline test that B2 asks for covers the behaviour.

## Follow-up

- Suggested doc note: the Apollo section of `docs/test-host.md` should mention the port move (base port 53989 in `sunshine.conf`, tunnelled 1:1). This is for whoever fixes B2; it was not done here.

Cleanup: Apollo uninstalled. The SudoMaker Virtual Display Adapter device and its driver (oem17.inf) were removed with pnputil. `C:\Program Files\Apollo` and the installer were deleted. The ssh tunnel was closed. The scratch identity and cookie jar were deleted. The VM was stopped, as it was found.
