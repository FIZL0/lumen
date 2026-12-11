# F14 discovery over Tailscale

Task F14 was to make Discovery find Hosts over Tailscale, not only on a LAN. Before this, a Client only found Hosts through mDNS, which does not cross a Tailscale network.

## What changed

- `crates/lumen-proto/src/discover.rs`: new module, exported as `lumen_proto::discover`. It collects candidates from three sources:
  - addresses you add by hand (`host`, `host:port`, `[v6]:port`, or a bare IPv6 address; default port 47989);
  - mDNS browsing of `_nvstream._tcp.local.` (link-local IPv6 is skipped, IPv4 comes first);
  - Tailscale peers, read from `tailscale status --json`, or else from the LocalAPI socket. Self and offline peers are skipped.
- A Host found by more than one route is probed once. Manual beats mDNS, and mDNS beats Tailscale.
- Every candidate gets one plain-HTTP serverinfo probe, with a 2 s timeout. Answers are merged by uniqueid, ignoring case.
- `crates/lumen-proto/tests/discover.rs`: integration tests, plus a synthetic fixture at `tests/fixtures/tailscale-status.json` (made-up names, 100.64.0.x and fd7a:115c:a1e0:: placeholder addresses).
- `crates/lumen-proto/Cargo.toml`: adds mdns-sd, serde, serde_json, and the tokio features process, net, io-util and macros.
- `Cargo.lock`: keeps socket2 at 0.6.5. Version 0.6.6 with its "all" feature, which mdns-sd needs, does not build for Windows (iucv_sockaddr and AF_IUCV errors).

## Why the probe needs a provider

Probes use HostClient, so a rustls provider must be installed first. lumen-app does this at start-up since F21.

## Checks

- `cargo test -p lumen-proto` passes. It has five integration tests: fixture parsing; one full run (merge by uniqueid with a case difference, a Host reached by both manual and Tailscale probed once, a silent Host and a closed port dropped, the whole run under 3 s with a 500 ms probe timeout); a peer found only through Tailscale; a probe of a silent Host timing out; nothing to probe finding nothing. Spec review found the LocalAPI fallback only knew the Linux socket path; the macOS open-source daemon's path was added. It also has two unit tests for address parsing and an empty status.
- `scripts/check-targets.sh` passes for host, iOS and Android. `cargo check -p lumen-proto` passes for x86_64-pc-windows-gnu and x86_64-apple-darwin.
- A live run on the dev machine, using a throwaway example (since deleted), found 3 Sunshine Hosts in 2.2 s with the default settings. Two of them were merged from mDNS and Tailscale.

## Not verified

- The CLI and LocalAPI read paths have no automated test. They need a real tailscaled, and the live run covered only the CLI path on Linux. The LocalAPI answered HTTP/1.0 status to a normal user.
- mDNS has no automated test, since it needs multicast. Only the live run covered it.
- Windows, macOS, iOS and Android were compiled but not run. Windows has a named pipe for the LocalAPI, which is not covered. The Windows installer always installs the CLI, so the CLI path should be enough there.
- On iOS and Android there is no tailscale CLI or socket, so Tailscale peers are not found there. An app has to pass the status JSON itself (`TailscaleSource::StatusJson`).

## Tried and failed

- A first cross-check failed because `tokio::join!` needs tokio's "macros" feature, which was only on in the dev-dependencies. The feature is now on for the normal build too.
