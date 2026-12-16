# F22 Tailscale Host discovery on iOS and Android

iOS and Android have no `tailscale` CLI or LocalAPI socket, so discovery listed no Tailscale peers there.

## What I did

- Chose to probe the Hosts the person saved or paired at their **MagicDNS names**, not to scan the
  100.64.0.0/10 range: Tailscale hands out addresses at random across that /10 (4 million addresses), so a scan
  is not possible, and no OS API lists the VPN's peers. The Tailscale app does set the tailnet's DNS (search
  domain and 100.100.100.100) on the phone, so a peer's bare MagicDNS name resolves to its Tailscale address.
  This finds a Host paired at home on the LAN again when the phone is away and on Tailscale.
- `discover.rs`: `TailscaleSource::MagicDns`, `DiscoverConfig::tailnet_names`, `magicdns_label` (Tailscale's
  own naming: first label, lowercased, other characters to `-`, at most 63 bytes) and `magicdns_candidates`.
  `MagicDns` is the default on iOS and Android. Desktop keeps `Auto` (CLI or LocalAPI) unchanged: the spec
  review flagged an `Auto` fallback to names as not asked for, so it was taken out.
- `lumen-app/src/hosts.rs`: `discover_config` passes every saved Host's name (one line, outside the task's
  files, as without it nothing would use the names).
- Tests (tests/discover.rs): label rules, one candidate per label, and a discover run where `localhost` stands
  in for the peer's name against a fake Host.

## Tried that failed

Nothing failed.

## Not verified

- A real phone on Tailscale, away from the home LAN, finding a saved Host by name: needs the person's phone and
  tailnet (a device check).
- A Host whose MagicDNS name Tailscale suffixed (`desk-1`, when two machines share a name) is not guessed.
- `magicdns_label` follows Tailscale's hostname clean-up (dnsname.SanitizeHostname) as I know it; it was not
  compared against names a real tailnet gives (no Tailscale source in `ref/`).
- A bare name can also resolve through the home router's DNS; that answer is still marked Tailscale. The Host
  is still one Host (merged by `uniqueid`), only the route's name is off.
- A Host renamed in lumen keeps its new name in the saved list, so its MagicDNS name will not match.
