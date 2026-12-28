# B117: log a connect that fails before the first picture

Date: 2026-12-28. Branch `task/B117`. Follow-up of R68 (`journal/2026-12-28-R68-first-stream-never-starts/README.md`).

When a connect failed before the first picture, lumen logged nothing. Only the alert showed it, so the log looked like
a silent hang.

Result: lumen now logs the reason. `scripts/network-drop-check.sh` stops waiting at once, keeps the logs and a
screenshot, and exits 2 when the Host did not answer.

## Reproduced before the fix (the check failing on main)

On main's code, with a scratch, uncommitted copy of `scripts/network-drop-check.sh` and a copy of `router.py`. In the
copy, the HTTPS port (base port minus 5) accepts the connection and never answers.

- The script printed "FAIL: no Stream" and exited 1.
- `lumen.log` ended at "connected to 10.77.0.1:62984", with no reason.

## Fix

- `connect_failed` in `crates/lumen-app/src/shell/host_list.rs` logs a warning: "the connect failed before the first
  picture: <reason>".
- `host_forgot_us` logs the same words when it ends a connect, because the Host no longer knows this Client. That path
  does not go through `connect_failed`. This is a choice: the log should show every failed connect, not only the
  first kind.
- Secrets: `lumen-proto`'s `HostError` drops URLs, and launch URLs carry the Stream key. The RTSP URL errors hold only
  fixed texts. I read the code and found no secret in the reasons.

## Script

- Stops waiting as soon as the failure is logged, and prints the logged line.
- Keeps `lumen.log`, `router.log`, `host.log` and `screen.png` in `target/network-drop-check/no-stream-DATE-TIME/`.
  Later runs do not overwrite that folder.
- Exits 2 when the reason says the Host did not answer ("did not answer", "timed out", or "did not accept the control
  connection"). Any other reason, or no reason, is exit 1.

## What was run

- Before the fix, with the silent router: "FAIL: no Stream", exit 1, as above.
- After the fix, with the same silent router, the script printed:
  `WARN lumen_app::shell::host_list: the connect failed before the first picture: 10.77.0.1:62989: the Host did not answer within 5s`
  Then "VOID: the Test host did not answer; run this again", and it exited 2.
- The committed script then ran with the normal router. All 12 checks passed, exit 0. The kept no-stream folder was
  still there.
- With only the RTSP port silent: "the connect failed before the first picture: RTSP: RTSP OPTIONS timed out", exit 2.
- A forgotten Client, live: `scripts/app-user.sh start`, `host forget`, then a click on the Host. lumen's log said
  "the connect failed before the first picture: The computer no longer knows this device. Pair with it again to
  connect."

## Not verified

- No unit test. `connect_failed` belongs to the window's shell, which needs a real window. The script is the check.
- Not run live: a control connection that the Host does not accept, giving exit 2.
- A Host that refuses the connection while its container still runs is exit 1, not void: it did answer. Not run live.
- A Stream that starts and then ends before its first picture: lumen logs the reason, but the script is past its wait
  by then and fails at the first colour check instead. Not run live.
- Systems other than Linux.
- Why the Host did not answer in T165. Still unknown, see R68.
