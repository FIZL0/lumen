# F50: Wake button on an offline Host's row

## What I did

- SavedHost has an optional `mac` (lumen.toml, left out when unknown, so older files still read). AppConfig::remember_mac saves it when a Connect succeeds; an all-zero or unreadable MAC keeps the old one. upsert_host keeps a saved MAC when discovery merges the Host again.
- Pairing reads serverinfo over plain HTTP, where the Host hides the MAC (all zeroes), so the MAC is saved at the first Connect, not at pairing.
- HostRow has `mac` and `offers_wake()` (offline and a MAC saved). The Host list shows Wake in place of the greyed-out Connect on such a row, and the note "Wake works on a LAN only" (wide: at the end of the detail line; narrow: a line of its own, as it was cut off at the end of the detail line on a phone screenshot).
- hosts::wake_host resolves the row's addresses and calls lumen_proto::wake::wake; the shell sends it off the UI thread and shows "Wake sent to NAME (Wake works on a LAN only). Refresh once it has started." or the error.
- Tests: crates/lumen-app/tests/wake_row.rs (offline row with MAC offers Wake, without does not, online does not, bad MAC does not, remember_mac, toml round trip and old config, wake_host without MAC errors). The ignored screenshot test in shell/ui/hosts.rs now also draws the Host list (hosts-desktop, hosts-phone); I looked at both PNGs.
- What failed: `cargo fmt --all` reformatted ~35 files this task does not touch (the repo is not fmt-clean); I restored them by name and kept only my files formatted.

## Not verified

- Waking a real sleeping Host: needs a Host with Wake-on-LAN on and a person to put it to sleep; the protocol side's packet is covered by F45's tests. The send itself is not run in the tests, as it would broadcast on the LAN.
- The other platforms (Windows, macOS, iOS, Android) were not built; the change has no platform code.
