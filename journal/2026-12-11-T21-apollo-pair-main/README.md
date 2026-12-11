# T21: pairing with Apollo from the code on main

The check: "pairing with Apollo from the code as committed on main succeeding". It could only pass once B2
(lumen-proto's HTTP client opens a fresh connection for each Host request) had landed.

## First session

B2 was still open and main had no fix (main at 32c19ad). Blocked with `--after B2`.

## Second session (after B2 merged, main at d6bddfd)

No code changed. This run only ran the live check, against main's code with no local changes
(`git diff main` empty; `crates/lumen-proto/src/http.rs:531` has `.pool_max_idle_per_host(0)`).

- Built `cargo build --locked -p lumen-proto --example pair_live`.
- Started the shared `windows-vm` container. It was stopped when found, and was stopped again afterwards.
- Installed Apollo 0.4.6 silently (`Apollo-0.4.6.exe /S`, from its GitHub release).
- Moved Apollo's base port to 53989 (`port = 53989` in `C:\Program Files\Apollo\config\sunshine.conf`), as T20
  did, because this machine already listens on 47984/47989. Tunnelled 53984/53989/53990 1:1 with `ssh -L`.
  - Gotcha: `echo port = 53989>> file` in cmd writes a trailing space ("53989 "). Apollo logs the value but
    keeps listening on 47989. Writing the file with PowerShell `Set-Content`, with no trailing space, fixed it.
- Set a scratch web UI login with `sunshine.exe config\sunshine.conf --creds`. It was deleted along with Apollo.
- Ran `pair_live 127.0.0.1 53989 <scratch-dir> <PIN> <wrong-PIN>` and posted the PIN with Apollo's
  `/api/pin`, once for each pairing try. Result, exit 0:
  - serverinfo (HTTP): Apollo AppVersion 7.1.431.-1, https_port 53984.
  - Wrong PIN: "wrong PIN detected, pairing cancel request sent".
  - Right PIN: "paired; Host certificate pinned (726 bytes)".
  - serverinfo (HTTPS): paired=true, state=SUNSHINE_SERVER_FREE, codecs=0x40001.
  - applist: Desktop, Steam Big Picture, Virtual Display.
- The connection-closed error that T20 hit at the first pairing request did not come back.

Cleanup: closed the tunnel. Ran Apollo's uninstaller, which left the service and a few files behind. Stopped
and deleted `ApolloService`, removed the `C:\Program Files\Apollo` folder, removed the SudoMaker Virtual
Display Adapter device and its driver (oem17.inf), deleted the installer, and deleted the scratch identity
and cookie jar. Stopped the VM. Windows says a reboot is needed to finish removing the device; the VM boots
fresh on its next start anyway.

**Not verified**
- Apollo's OTP pairing and its per-client permissions: not part of this check.
- The person's own Hosts over Tailscale: checks run without a person must not use them.
