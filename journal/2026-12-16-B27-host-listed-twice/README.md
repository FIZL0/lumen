# B27 Host listed twice after pairing

Found in T56 on the iPhone 15 Pro. A paired Host showed twice on the Host list: once under My computers, and again under Found nearby as "Added by address" with Pair.

## Cause
- The person added the Test host lumen-test-host by one typed address and paired it by another (T56: "both rows came from typed addresses"). The added entry was saved with no uniqueid. Pairing saved a second entry with the uniqueid, since `upsert_host` only merges by uniqueid or a shared address.
- Discovery answered on both addresses with one uniqueid. But the refresh handler (shell/mod.rs, UserEvent::Discovered) upserted with no addresses, so it only ever reached an entry that already had the uniqueid. The added entry never learned it, and the two entries were never merged.
- `merge_hosts` then made two rows with the same uniqueid: the added one, unpaired and online (found by its address), showed under Found nearby as "Added by address" with Pair.

## Why F55's check missed it
- F55's Host list tests draw hand-made rows (`sample_rows`), each with its own uniqueid. The duplicate is made before the UI, in the saved entries and in `merge_hosts`, from two saved entries for one Host. No test built rows from such a config.

## Reproduced (before the fix)
- New test `a_host_saved_twice_shows_once_under_my_computers` in crates/lumen-app/src/shell/ui/hosts.rs. It builds the config of two saved entries (one added by address, one paired), a discovery answer on both addresses, and rows from `merge_hosts`, then draws the Host list on a phone screen.
- On main's code it fails: "assertion `left == right` failed: the Host shows 2 times", left 2, right 1 (before.txt).

## Fix
- `AppConfig::learn_host` (config.rs): what discovery learned (uniqueid, name, addresses seen) goes to every saved entry with that uniqueid, or with no uniqueid and one of those addresses. Entries that turn out to be one Host merge into the first one: paired if either was, every address kept, the MAC kept. The refresh handler calls it instead of the old upsert. So Forget then removes the whole Host.
- `merge_hosts` (hosts.rs) folds saved rows with the same uniqueid into one, as a guard for the time before a discovery has merged the saved entries.
- Tests: crates/lumen-app/tests/host_saved_twice.rs (merge, Forget after the merge, other Hosts untouched, rows folded).

## After the fix
- The same test passes: one row, under My computers. A tap gives Connect (after.txt).

## Not verified
- On the iPhone 15 Pro itself: not run here. T56's end-to-end `scripts/iphone-check.sh all` stays with T69. In T56 the Mac `ssh mba` timed out and the rig's WebDriverAgent would not launch. This task tried the Mac first: `ssh mba` still times out ("connect to host mbas-macbook-air port 22: Connection timed out"), and the script's first step needs it, so the run was not started. The fix is covered by the offline test that reproduces the exact two-entry config.
