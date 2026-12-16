# B22 iOS finds no Hosts on the LAN

The person's iPhone (iphone192) listed no Hosts on the home Wi-Fi, though Moonlight on the same phone does.

## Reproduce

The bug shows only on an iPhone with a Host announcing on its Wi-Fi. The test iPhone here (iphone15) is on USB,
and the only Host near is the windows-vm, which agents must not start, so the phone run was not done here.

What the code shows on main (before): lumen-proto's LAN discovery on iOS is mdns-sd, which opens its own
multicast sockets to 224.0.0.251. Since iOS 14 that needs Apple's restricted multicast entitlement, which lumen
does not have, so the sockets get nothing. Before capture, on main's code:

    $ cargo tree --locked -p lumen-proto --target aarch64-apple-ios -e normal --depth 1 | grep mdns
    5:├── mdns-sd v0.19.2

After the fix the same command prints nothing: mdns-sd is no longer built for iOS.

## What I did

- `bonjour.rs`: a `Browser` trait and `DnsSd`, which browses `_nvstream._tcp` in `local.` with libSystem's
  `DNSServiceBrowse`, resolves each instance (`DNSServiceResolve`) and looks up its host's IPv4 and IPv6
  addresses (`DNSServiceGetAddrInfo`), all in one `poll` loop on a blocking thread until the wait ends. This
  goes through mDNSResponder, which needs only `NSBonjourServices` (`_nvstream._tcp`, already in
  ios/project.yml) and the Local Network permission (`NSLocalNetworkUsageDescription`, also there).
- The answers map to the same candidates as mDNS elsewhere (`Source::Mdns`, IPv4 first, link-local IPv6
  skipped, the instance name as label, a Host seen on two interfaces kept once).
- `discover.rs`: `mdns_candidates` uses Bonjour on iOS and mdns-sd elsewhere; mdns-sd is now a dependency only
  off iOS. macOS keeps mdns-sd (the brief allowed it "if simpler"; it works there and was not reported broken).
- tests/bonjour.rs: BSD `sockaddr_in`/`sockaddr_in6` bytes to addresses, service answers to candidates, and the
  trait through a fake browser.
- Checks run: `cargo clippy -p lumen-proto` for aarch64-apple-ios, aarch64-apple-darwin, x86_64-pc-windows-gnu,
  aarch64-linux-android and Linux, all clean; the tests above pass on Linux.

## Tried that failed

- `cargo clippy --tests --target aarch64-apple-ios` cannot build `ring` without Apple's SDK here; the library
  check (which is what the brief asks for) passes.

## Not verified

- The phone run: on an iPhone on the home Wi-Fi, Hosts show up in lumen without typing an address. Needs the
  person's phone and a Host on that Wi-Fi.
- That the dns_sd symbols link: no Apple linker or SDK on this Linux machine; `cargo check` does not link.
  The functions are part of libSystem on iOS, which every app links.
- The `DnsSd` loop itself runs only on Apple; only its pure parts (address bytes, mapping) are tested here.
