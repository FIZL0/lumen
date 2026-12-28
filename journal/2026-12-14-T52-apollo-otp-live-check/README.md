# T52: live check of pairing with Apollo's one-time PIN (F46)

Done on 2026-12-28 against the Apollo test host (Apollo 0.4.6 in this desktop's windows-vm), through the real
app window. Pairing with Apollo's one-time PIN works. A wrong passphrase is refused, and the right PIN pairs
the Client with nobody typing on the Host. The first Connect was refused with 403 until the Client's
permissions were set on Apollo. After that the Windows desktop streamed.

History: blocked on 2026-12-14, as no Apollo Host was reachable by agents. T116 put one on this desktop, and
T46 landed.

## Results

- (a) Real PIN, wrong passphrase: lumen says "Pairing failed: the one-time PIN or its passphrase did not match,
  or the PIN expired (it lasts 3 minutes)". The Host stays unpaired.
- (b) Right PIN and passphrase, nobody typing on the Host: lumen says "Paired with <Host>". The Host moves to
  My computers. Apollo's client list shows the Client under the device name set with the PIN (lumen-app-user).
- (c) First Connect: refused with "launch: the Host refused the request: 403 Permission denied". This is
  Apollo's default, not a Pairing fault. Only its first paired Client gets every permission; later ones view and
  list (perm 50331648). After the Client was given every permission (through /api/clients/update, which Apollo's web page calls too),
  Try Again streamed the Windows desktop (1920x1080, H.264). A picture was seen, and the first audio packet was
  logged.
- (d) Expired PIN: a PIN 3 min 18 s old, never used, with its right passphrase, failed with the same message as (a).
  The Host stayed unpaired and Apollo's client list had no new Client.

Pictures: wrong-passphrase.png (a) and paired.png (b). No screenshot of the filled form is kept, because it shows a PIN.

## How it was run

1. `scripts/apollo-host/up.sh`
2. `scripts/app-user.sh start apollo`
3. `scripts/apollo-host/unpair.sh lumen-app-user`
4. In lumen, the Host's "..." menu, then Forget. Then Pair.
5. "Nobody there? Use Apollo's one-time PIN". Type the PIN and the passphrase, then "Pair with the one-time PIN".
6. The PIN came from `scripts/apollo-host/otp.sh <passphrase> lumen-app-user`, which logs in to Apollo's web UI
   and POSTs /api/otp, as a person does under PIN, OTP Pairing. It prints only the 4-digit PIN. The script
   exists because no script made one.
7. At the end: `scripts/app-user.sh stop` and `scripts/apollo-host/down.sh`.

## Follow-ups

- F88: say in plain words what to do when Apollo refuses the first Connect with 403.
- B126: `pin.sh` and `unpair.sh` put the test host's password on jq's command line. The spec review found it in
  `otp.sh`; fixed there, and `otp.sh` was run again on Apollo after the fix (it made a PIN; not paired with again).

## Not verified

- The web page's own OTP Pairing tab was not clicked. The script calls the same /api/otp.
- Pairing from a phone. The iPhone line in docs/checks.md stays open.
