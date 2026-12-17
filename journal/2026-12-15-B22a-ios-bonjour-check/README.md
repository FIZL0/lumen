# B22a iOS finds no Hosts on the LAN: the rest of B22

B22 moved iOS LAN discovery from mdns-sd (raw multicast sockets, which iOS 14+ blocks without Apple's
multicast entitlement) to the system's Bonjour (`DNSServiceBrowse`/`Resolve`/`GetAddrInfo`, crate
`lumen-proto`, `bonjour.rs`). It landed as part: its journal left as unverified (1) that the dns_sd symbols
link, (2) that the `DnsSd` poll loop works against real Bonjour, (3) the phone run. B22a is that rest.

## What I did

- Added an opt-in live test, `dns_sd_finds_hosts_on_the_lan` in `crates/lumen-proto/tests/bonjour.rs`
  (Apple only, `#[ignore]`, so the gate stays offline). It browses with the real `DnsSd` and asserts a Host
  is found with a usable address. It only browses through mDNSResponder; it sends the Hosts nothing.
- Ran the same browse on the Mac (`ssh mba`, macOS 15, on the home LAN 192.168.0.x). The test file itself
  could not build there (see below), so a throwaway crate in the session scratchpad that depends only on
  `lumen-proto` called `DnsSd.browse("_nvstream._tcp", wait)`:

      service "omarchy-desktop" at omarchy-desktop.local. port 47989: [fe80::7c14:569d:5f06:1a99, 192.168.0.118]
      service "omarchy-corsairai" at omarchy-corsairai.local. port 47989: [fe80::ee2c:cea7:24b1:a49, 192.168.0.8]
      candidate 192.168.0.118:47989 Some("omarchy-desktop")
      candidate 192.168.0.8:47989 Some("omarchy-corsairai")
      2 services in 3s

  Same two services with a 2 s wait (the app's `DEFAULT_MDNS_WAIT`) and with 1 s. `avahi-browse` on the
  desktop lists the same two Hosts. So the Bonjour code links against libSystem, browses, resolves, looks up
  addresses and maps them to candidates (link-local IPv6 dropped) on a real Apple system. That iOS behaves the
  same is an assumption, not a check: both use this libSystem API and mDNSResponder, and the known iOS
  difference is the permission (NSBonjourServices + Local Network), which the app has.
- After review: the live test now waits the app's own `DEFAULT_MDNS_WAIT` (2 s). The committed
  `tests/bonjour.rs` was compiled and run on the Mac as a test target of the scratch crate (no FFmpeg
  dev-dependencies): `cargo test --test bonjour -- --include-ignored` → 7 passed, the live one listing
  omarchy-corsairai (192.168.0.8) and omarchy-desktop (192.168.0.118), finished in 2.00 s.
- Built the iOS app from this branch (main's code plus the test above) with `scripts/iphone-check.sh build`
  on the Mac: it builds and links. The binary imports `_DNSServiceBrowse`, `_DNSServiceResolve` and
  `_DNSServiceGetAddrInfo` and has no `mdns_sd` in it; its Info.plist has `NSBonjourServices =
  [_nvstream._tcp]` and a `NSLocalNetworkUsageDescription`.

## Reproduce

The bug is on an iPhone: lumen built before B22 lists no Hosts on the home Wi-Fi. The check that shows it is the
phone run: install lumen from before B22 (5cbe063) and from this branch on the iPhone 15 Pro, tap Refresh, and
look for "omarchy-desktop" / "omarchy-corsairai" under Found nearby. In the first session the iPhone 15 Pro was
not on USB (`scripts/iphone-tool.sh`: "the iPhone 15 (…) isn't on USB, or isn't trusted", exit 69). In the
second, WebDriverAgent would not start (below). So neither the before nor the after phone run was done, and the
bug was not reproduced.

### Second try with the phone (2026-12-16 and 12-17)

The runner handed the iPhone 15 Pro over (`scripts/iphone-tool.sh`: free). I built and signed two apps on the Mac
(`scripts/iphone-check.sh build` + `sign`, separate Mac folders): "before" from 5cbe063 (just before B22) and
"after" from this branch. The Mac slept in the middle of the first try (ssh timed out); a `caffeinate -i -s` on the
Mac for the second try kept it up. I took the phone's lock (`ui-15.sh lock B22a`) and installed the before app,
but no screen could be checked:

- WebDriverAgent would not start: `wda.log` says `Failed running WDA ... LaunchAppWithStdIo: failed to launch
  app: launchApp: failed to get PID`. The phone's screen was off (go-ios screenshots all black), and `wake`
  needs WebDriverAgent.
- `ui-15.sh B22a reboot` (which should bring WebDriverAgent back and unlock) ended with the same error.
- pymobiledevice3's HID key press (wakes without WebDriverAgent) refused: the mounted developer disk image is
  17C529, not 27B52 (no `displayservice`). iFizBox's docs/iphone15.md says not to run
  `mounter auto-mount --replace` (it hangs cryptexd), so I stopped there and released the lock.

The failure began before my reboot, on the first `wake`. So the phone rig, not lumen, stopped the check.

## Tried that failed

- `cargo test -p lumen-proto --test bonjour -- --ignored` on the Mac: lumen-proto's dev-dependencies
  (lumen-decode) need FFmpeg, which the Mac does not have. I did not install it there; the scratch crate above
  ran the same code instead.

## Not verified

- The phone run (before and after), on the iPhone 15 Pro or the person's iphone192. The first session found
  the iPhone 15 Pro off USB. In the second, WebDriverAgent would not start on it (above). So the bug was not
  shown on an iPhone, and the fix was not seen there. What did run: the same Bonjour code on macOS found both
  LAN Hosts, and the iOS app links with it. Needs the person's phone: install the latest lumen on the home Wi-Fi
  and see the Hosts under Found nearby without typing an address.
