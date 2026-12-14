# F45 Wake: magic packet in lumen-proto

The protocol side of Wake for an offline Host (docs/ux.md, host list).

## What I did

- `crates/lumen-proto/src/wake.rs`: `MacAddress` (parses `aa:bb:..`, `aa-bb-..`, bare 12 hex digits;
  refuses all zeroes, which the Host reports when it has no MAC), `magic_packet` (6 × 0xFF, then the MAC 16
  times, 102 bytes), `wake_targets` and async `wake`.
- Targets, learned from moonlight-qt's behaviour (not its code): ports 9 and 47009 as they are, plus the
  Host's stream ports 47998/47999/48000/48002/48010 moved by its HTTP port offset; sent to each known address
  and to 255.255.255.255. IPv6 known addresses are sent to directly when an IPv6 socket opens.
- `crates/lumen-proto/tests/wake.rs`: packet bytes, MAC parsing, targets (default and moved HTTP port, no
  known address), and a real send over loopback to a UDP listener.
- Glossary: added "Wake".
- Filed F50: the Wake button on an offline row and saving the MAC in lumen-app. The task's files were
  lumen-proto only; the app's host list belongs to other files.

## Decisions

- No per-interface broadcast (moonlight-qt walks every NIC's broadcast address): that needs a platform
  interface list, so a `cfg` per OS. The limited broadcast 255.255.255.255 plus the known addresses covers
  the usual one-LAN case. If a multi-NIC machine fails to wake, add per-NIC broadcast later.

## Not verified

- Waking a real machine: needs a Host that sleeps on a LAN with Wake-on-LAN on; no such check may run from
  here (no real hosts in tests), and the button that would trigger it is F50.
- Windows, macOS, iOS, Android builds: only Linux built here; the module uses only tokio UDP and std, no `cfg`.
