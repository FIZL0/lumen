# B48: a Host that forgot this device is shown as not paired, with Pair

Result: fixed. Source: finding M5 in `docs/research/app-use-verdicts.md`.

## Cause

The Host list row went by the saved `paired` flag. A 401 from the Host did not clear that flag, and nothing in lumen-app acted on a 401. So a Forgotten Host kept its green dot.

## Reproduced (before the fix)

Yes. On main's code, the new test `a_401_makes_the_row_unpaired_and_its_details_offer_pair` (`crates/lumen-app/tests/host_forgot_us.rs`) failed with "the Host keeps its green dot". The error text was "127.0.0.1:…: the Host refused the request: 401 The client is not authorized. Certificate verification failed." The log is `before.txt`.

- The test pairs a Client with a mock Host. The mock Host then answers 401 over HTTPS.
- The test draws the Host list and Host details without a GPU.
- In that before run, the step after the error was main's own. It rebuilds the rows and changes nothing.
- The one test-support addition is the painted dots' colours in `shell/phone_shots.rs`.
- The real-app before picture is R55's: `../2026-12-21-R55-app-use-verdicts/host-forgot-lumen.png`.

## Fix

- lumen-proto: `HostError::host_forgot_us` (a 401), and `HostClient::host_forgot_us`. Any HTTPS request of this Client or its clones that gets a 401 counts. So `/launch`, `/resume`, `/applist` and `/displays` count too.
- Only a 401 over HTTPS counts, where the Host's certificate shows it is the Host. The spec review found that a 401 over plain HTTP, from another device at a reused address, unpaired the Host too; fixed, with the test `a_401_over_plain_http_is_not_the_hosts`.
- Clipboard requests are left out. Apollo also answers 401 there for a missing permission.
- lumen-app: `hosts::connect` returns `ConnectError::ForgotUs`.
- lumen-app: `AppConfig::host_forgot_us` clears `paired` and remembers the uniqueid in `forgot_us` in lumen.toml. The words stay after a restart, until the Host is paired again or forgotten.
- Host list row: orange dot, "No longer knows this device", and Pair. The row moves to Found nearby, like every unpaired Host.
- Host details: "The computer no longer knows this device. Pair with it again to connect.", with Pair and Forget.
- The failed-connect alert says the same. It offers Pair instead of Try Again.
- When a Stream is started again after a drop and gets the 401, the Host list says so too.

## After

All 5 tests in `host_forgot_us.rs` pass. The log is `after.txt`.

## Live check

Done on the release build from `scripts/app-user.sh`, with headless sway and the Sunshine Test host. All Clients were unpaired through Sunshine's API.

- Tap on the Host gives the alert (`alert.png`).
- Cancel, then Host details (`details.png`).
- Pair from the details and Pair from the alert both paired again, with a real PIN. The row was green under My computers again.
- The Host was killed during a Stream, and its Clients were emptied. The Stream was started again. lumen's automatic restart got the 401, and the Host list says so (`stream-ended.png`).

## Limits

- A search cannot tell that a Host forgot this Client. A search asks over plain HTTP, which never says it. So the row stays green until the first request over HTTPS, a Connect.
- If Clients are unpaired during a Stream, Sunshine ends the Stream gracefully, with no 401. So the row changes at the next Connect.

## Not verified

- Apollo's 401 on a real Apollo. Only Sunshine was tried. `docs/protocol.md` says permission refusals there are 403, except for the clipboard.
- Phones. The screens are shared code, and the test draws them at 390x844.
