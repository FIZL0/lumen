//! Whether a Host is remote: reached through a tunnel (Tailscale) or over the internet, not on the local network.
//!
//! A remote Stream asks for smaller video packets. A tunnel carries less per packet than a LAN does (Tailscale
//! 1280 bytes), so LAN-sized packets are split on the way, and losing one piece loses the whole packet.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// True for a tailnet address (100.64.0.0/10, fd7a:115c:a1e0::/48) or a public one; false for this machine and
/// the private and link-local ranges of a LAN. Takes the address the Stream goes to, so a MagicDNS name counts
/// by what it resolved to.
pub fn is_remote(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => !is_lan_v4(ip),
        IpAddr::V6(ip) => is_tailnet_v6(ip) || !is_lan_v6(ip),
    }
}

/// 100.64.0.0/10 is in none of these ranges, so a tailnet address is remote.
fn is_lan_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

fn is_lan_v6(ip: Ipv6Addr) -> bool {
    ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
}

/// Tailscale's own range, inside the unique local addresses a LAN may also use.
fn is_tailnet_v6(ip: Ipv6Addr) -> bool {
    ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0]
}
