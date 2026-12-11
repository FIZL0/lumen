# T24: a live check of Apollo's clipboard during a Stream

Date: 2026-12-11. Branch `task/T24`.

T24 runs the check F23 skipped: `HostClient::clipboard_text` and `HostClient::set_clipboard_text` against a real Apollo
Host with a running Stream. The Host is Apollo 0.4.6 in the `windows-vm` container (see `docs/test-host.md`).

## What changed

- `crates/lumen-proto/examples/clipboard_live.rs` (new). It runs four steps:
  1. Clipboard get with no Stream must be refused with 403 (`ClipboardRefusal::NoStream`).
  2. `/launch`, the RTSP handshake and the ENet control stream.
  3. Set a fresh text, "lumen clipboard héllo ✓" plus a random hex nonce on a second line. Then get must read the same text back. CRLF line ends are normalised.
  4. `/cancel`, then get must be refused with 403 again.
- `docs/test-host.md`: the Apollo section now says how to reach the Host, adds the installer gotcha, and adds a section for this check.
- `src/` was not changed. The live check found nothing to fix.

## Setup

- Apollo 0.4.6 installed silently in the `windows-vm` container (`Apollo-0.4.6.exe /S`), with the stock ports 47984, 47989, 47990 and 48010.
- A scratch web login was made with `sunshine.exe config\sunshine.conf --creds`, and deleted afterwards.
- The Host is reachable directly at the container's Docker bridge address (172.17.0.3 this time; get it with `docker inspect windows-vm --format '{{.NetworkSettings.Networks.bridge.IPAddress}}'`). dockurr/windows runs in NAT mode and forwards the container's ports, TCP and UDP, to the guest. So no ssh tunnel and no port publishing are needed, the Stream's UDP ports work, and the stock ports do not clash with this machine's own Sunshine on 127.0.0.1.

## Problems

- The first `Apollo-0.4.6.exe /S` hung for more than 5 minutes with nothing installed. T21's cleanup had left the registry key `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo`. The installer likely showed a hidden prompt in the non-interactive ssh session. The installer was killed, the key was deleted, and `Apollo-0.4.6.exe /S` was rerun in the foreground over ssh. It installed in under a minute.
- `start /b` from ssh ended the installer when ssh closed.
- `timeout /t` fails over ssh ("Input redirection is not supported"). Use `ping -n N 127.0.0.1 >nul` instead.
- Pairing: the PIN was posted with Apollo's `/api/login` and `/api/pin`, retried each second. It was accepted on the 25th try, because the client took a while to reach the PIN wait. Apollo gives the first Client it pairs every permission, clipboard included.

## Result

Two runs, the first with a fresh Pairing and the second with the saved Pairing. Both exited 0:

- AppVersion 7.1.431.-1.
- Get before the Stream was refused, because no Stream was connected.
- Launched Desktop. RTSP control port 47999, encryption 0x5.
- Set was accepted (39 bytes).
- Get read back the same text (40 bytes, because Windows returns CRLF line ends).
- Control stream rtt 1 ms, then 5 ms.
- The first `/cancel` try timed out at 5 s and the second answered, as known from T22.
- Get after `/cancel` was refused again.

Proof on the Host side: a scheduled task run with `/it` in console session 1 (user runner) read `Get-Clipboard` and returned "lumen clipboard héllo ✓\r\nrun 1f47fcd2". That is the exact nonce of run 2, with UTF-8 intact. So Apollo set the real Windows desktop clipboard.

Extra: a second Client paired afterwards, with the default permissions (view and list), got "this Client has no clipboard permission" (401, `ClipboardRefusal::NoPermission`) on its first get. F23 maps it as it should.

## Cleanup

- `Uninstall.exe /S` was run.
- The SudoMaker driver (oem17.inf) was deleted, and device ROOT\DISPLAY\0000 was removed.
- `C:\Program Files\Apollo` and the installer were removed. The uninstall registry key was confirmed gone this time.
- Scratch pairing dirs, the password and the cookie jar were deleted.
- The VM was stopped, as it was when found.

## Not verified

- Apollo's clipboard over Tailscale, or on the person's own Hosts. The rules forbid real Hosts as targets.
- Clipboard with a real video or audio Stream decoded. Only the control stream ran; no video or audio pings were sent.
- Text longer than a short line, and non-text types. Apollo supports only type=text.
- The 401 path during a Stream. The second Client stopped at step 1, before launching.
- A GPU-backed Apollo. The VM has no GPU, so it used software H.264.
