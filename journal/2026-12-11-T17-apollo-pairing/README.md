# T17: pair lumen-crypto with a live Apollo Host

Date: 2026-12-11. This runs the check that T15 left open: pair lumen-crypto (the Client's identity and Pairing crypto) with a real Apollo Host. T15 paired with Sunshine only.

## Setup

- Apollo 0.4.6 (`Apollo-0.4.6.exe` from github.com/ClassicOldSong/Apollo) is Windows only, so it ran in the `windows-vm` container on this machine (Windows Server 2025, no GPU). It was installed silently with `Apollo-0.4.6.exe /S`. It runs as ApolloService. With no GPU it still found software H.264 (libx264) and listened on 47984, 47989 and 47990.
- The web UI login was set with `sunshine.exe config\sunshine.conf --creds <user> <pass>` in `C:\Program Files\Apollo`, then the service was restarted. The credentials were generated locally, kept only in the session scratchpad and deleted after the run.
- The Host was reached through an SSH tunnel over the VM's port 2222: local 58984, 58989 and 58990 to the VM's 47984, 47989 and 47990.
- This is not the Test host. The Test host is a Sunshine container on this machine, and Apollo is a Host in the VM.

## What changed

- Nothing in the repo's code. This is a Live check run by hand, with the existing `crates/lumen-crypto/examples/pair_live.rs` from T15.
- A how-to for `docs/test-host.md` ("Apollo in the Windows VM") was written, but the spec review flagged it as outside the task, so it was taken out and filed as a follow-up. The steps above and below are enough to repeat the check. Use `ssh ... -p 2222 runner@127.0.0.1` as the tunnel target, and give curl the identity dir's `<dir>/client-cert.pem` and `<dir>/client-key.pem`.

## Verification

- `cargo run -p lumen-crypto --example pair_live -- 127.0.0.1:58989 <pin> lumen-t17 <dir>`, with a random 4-digit PIN. The PIN was entered through Apollo's web API, not through `scripts/test-host/pin.sh`. Apollo has no basic auth, unlike Sunshine. `POST /api/login` with JSON `{username, password}` set an `auth` cookie. Then `POST /api/pin` with JSON `{pin, name}` and that cookie returned `{"status":true}`.
- All four Pairing steps passed and "paired" was printed.
- curl over HTTPS on 58984 with the saved `client-cert.pem` and `client-key.pem`: `/serverinfo` returned 200 with PairStatus 1. `/applist` listed Desktop, Steam Big Picture and Virtual Display.
- Without a client cert the TLS handshake is refused (tlsv13 alert, certificate required).
- Wrong PIN (the client's PIN differed from the one entered on the Host): the client stopped at step 3 with "the Host's answer does not match: the PIN was probably wrong", exit 1.
- Failed attempt: the first try posted the PIN to `/api/pin` once, after 3 s. Apollo answered `{"status":false}`, because its pairing-session map was still empty and the client's request had not reached it yet. The client then waited at step 1 until the 60 s timeout. Retrying `POST /api/pin` every second until `status` is true fixed it. Next time, it is expected to be true on the first second.
- Cleanup: Apollo uninstalled with `Uninstall.exe /S`. Its leftover SudoMaker Virtual Display Adapter device and driver package were removed with pnputil. `C:\Program Files\Apollo` and the installer were deleted, the tunnel was closed, and the VM was stopped. It was stopped before the run, so it is back as it was.

Result: lumen-crypto's Pairing steps 1-4 work with Apollo 0.4.6 as well as with Sunshine.

## Not verified

- Step 5 (HTTPS pairchallenge) from lumen code: it waits for lumen-proto's TLS client (F2). Covered here by curl with the saved cert, as in T15.
- Apollo features beyond plain pairing, such as OTP pairing and per-client permissions. They are not part of this check.
- The person's own Hosts over Tailscale: not used, as the rules forbid real Hosts in agent checks.
