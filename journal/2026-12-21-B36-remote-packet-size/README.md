# B36: ask remote Hosts for 1024-byte video packets (2026-12-21)

Task: Streams to a Host over Tailscale asked for LAN-sized (1392-byte) video packets, above Tailscale's 1280 MTU, because session.rs never set `StreamConfig.remote`.

## What was done

- New crates/lumen-app/src/remote.rs with `is_remote(ip)`: true for 100.64.0.0/10, fd7a:115c:a1e0::/48 and public addresses; false for loopback, private, link-local and other unique local addresses. IPv4-mapped IPv6 counts as IPv4.
- New `stream_config` in session.rs builds the RTSP settings and sets `remote` from the address the Stream goes to (Connected.ip, already resolved, so a MagicDNS name counts by what it resolves to).
- The Client now logs `remote` and the packet size when a Stream is set up.
- `remote` already made lumen-proto keep back 500 kbps of bitrate and turn off DSCP (QoS) tagging; those now apply to remote Hosts too.
- Offline: crates/lumen-app/tests/remote_packet.rs, 4 tests, pass (tailnet, public, LAN, this desktop; range edges included).

## Reproduced before the fix

- A release build of main (84c6339) ran `lumen live-check` against the Test host at this desktop's tailnet address (TEST_HOST_BIND, its own container name, port 60989, debug log). It fails: the Host's log shows `x-nv-video[0].packetSize:1392`, qosTrafficType 5 (video) and 4 (audio). 1024 was expected.

## After (same check, fixed build)

- Tailnet address: packetSize 1024, qosTrafficType 0 and 0, 60.0 fps average, 0 dropped.
- MagicDNS name of this desktop: 1024, 60 fps.
- 127.0.0.1: still 1392, 60 fps.
- Encryption was 5 (video not encrypted). With video encryption on, the announced size is 32 bytes less (992), as before for LAN (1360).

## Failed attempt

- `live-check.sh --test-host <address>` does not take another address (its 127.0.0.1 is fixed), so the check used up.sh, pin.sh and `lumen live-check` directly.

## Known limit

- A Host reached by its private LAN address through a Tailscale subnet router or another VPN looks like a LAN Host and keeps 1392. The brief asks private addresses to keep 1392.

## Not verified

- That the stutter is gone on a real tailnet link. The check streamed from this desktop to its own tailnet address, which does not cross the tunnel, so it shows the size asked for, not the fragmentation or its loss.
- A live IPv6 tailnet Stream: the Test host published only the IPv4 address. The IPv6 range is covered by the offline test only.
