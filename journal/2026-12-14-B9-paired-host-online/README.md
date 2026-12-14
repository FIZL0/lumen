# B9: a newly paired Host showed offline on the iPhone

Found by T4's live check (`scripts/iphone-check.sh`). After Pairing, the Host row said offline and Connect was
greyed out until the person tapped Refresh.

## What I did

- Cause: the person pairs by a typed address, and that address was never added to the list. The launch-time
  discovery never looked at it. After Pairing, the app saved the Host and rebuilt the Host list from the last
  discovery (`hosts::merge_hosts`). That list did not contain the new Host, so its row said offline.
- Why B2's check missed it: B2 (commit 20741d7, open a fresh connection per Host request) fixed Pairing failing
  in lumen-proto. Its test, `crates/lumen-proto/tests/host_closes_idle.rs`, only checks that the next request on
  the same HostClient succeeds. It never looks at the app's Host list after Pairing. This bug is in the app
  shell (`crates/lumen-app`), so it is a separate bug that B2's fix made visible, not a repeat of B2.
- Reproduced first: added `crates/lumen-app/src/shell/paired.rs` with `rows_after_pairing()` holding main's
  logic (upsert the Host, then `merge_hosts`), and the test `shell::paired::tests::host_paired_by_typed_address_is_online`.
  Before the fix, on main's logic: `cargo test --locked -p lumen-app paired` FAILED with "the newly paired Host shows as offline" (paired.rs:39).
- Fix: `rows_after_pairing` marks the newly paired Host's row online, since it just answered every Pairing step.
  The `UserEvent::Paired` handler in `crates/lumen-app/src/shell/mod.rs` uses it, then starts a new look for Hosts.
  That look includes the saved address, so a later rebuild of the list keeps it online.
- `scripts/iphone-check.sh` no longer taps Refresh after Pairing. It waits for Connect directly.

## Tests

- The same test after the fix: 2 passed. A second test checks that other saved Hosts keep their state.

## Not verified

- `scripts/iphone-check.sh` was not run. No iPhone is reachable from this machine for agents; only the t490
  laptop is. So the dropped Refresh tap and the on-phone look are untested. A person with the iPhone should run
  `scripts/iphone-check.sh` and confirm Connect is open right after "Paired with lumen-test-host".
