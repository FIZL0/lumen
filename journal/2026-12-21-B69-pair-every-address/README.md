# B69: Pair tries every address of the row

Result: fixed.

## Cause

The Host list's Pair passed only the row's first address on. So did the Pair on the failed-connect alert and the One-time PIN pairing. Connect tries all of a Host's addresses. So a Host saved with a LAN address and a Tailscale address, reached over Tailscale, could not be paired again.

## Reproduced (before the fix)

Yes. On main's code, the new test `pair_reaches_the_host_on_its_second_address` (`crates/lumen-app/tests/pair_addresses.rs`) failed with "Pair gave up: could not reach the Host: ... Connection refused". The log is `before.txt`.

- Nothing listens on the row's first address. A mock Host that does the Host side of Pairing listens on the second.
- In that before run, the test's pair step called `hosts::pair_host` with the row's first address, as main's shell did.
- In the after run, it uses the new functions, as the shell does now.

## Fix

- `hosts::PairTarget` (lumen-app) lists the address asked for first, then the row's other addresses, and the row's uniqueid.
- `hosts::address_to_pair` asks each address for serverinfo in order. It returns the first address where the row's Host answers.
- `shell/host_list.rs` calls both before `pair_host` and `pair_host_otp`.
- A single address is not asked first, so pairing by a typed address is unchanged.
- A different Host answering at an address (somebody else's LAN) is passed over. It is used only when the row's own Host answers nowhere. A reinstalled Host has a new uniqueid, and it could be paired before this change, so this keeps that working.
- The spec review found that the PIN showed before an address had answered, when the Host still refuses it. Now, for a row with several addresses, the PIN shows only once one answers, and the sheet's web page port comes from that address.
- The review also found that a typed address with no port did not match its row. It does now.

## After

All 5 tests of `pair_addresses.rs` pass. The log is `after.txt`.

## Limits

- A silent address takes up to 5 s to give up on (the request timeout). With several addresses, the sheet says "Making a PIN…" until one answers.

## Not verified

- The taps in the running app, and the PIN waiting for the address. The test calls the same functions the Host list calls, but does not draw the shell.
- Pairing over real LAN and Tailscale addresses with a real Host.
- One-time PIN pairing with a real Apollo. It shares the address choice.
